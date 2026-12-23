//! Trusted local client. Only fixture pairing can enable autostart.
use base64::{Engine, engine::general_purpose::STANDARD};
use branchraft_domain::{Generation, Revision};
use branchraft_wire::{
    self as w, Frame, Request as Req, ResultBody as Body, Terminal, V1,
    local::{self, Pairing, invalid},
};
use nix::{
    poll::{PollFd, PollFlags, poll},
    sys::termios::{self, SetArg},
};
use std::{
    io::{self, BufRead, BufReader, IsTerminal, Read, Write},
    os::{fd::AsFd, unix::net::UnixStream},
    path::Path,
    process::{Command, ExitCode, Stdio},
    thread,
    time::{Duration, Instant},
};

const HELP: &str = "Set BRANCHRAFT_HOME to a private fixture directory. Commands:
  branchraft pair | doctor | snapshot | watch AFTER | shutdown
  branchraft agent list | agent create ID NAME KEY
  branchraft agent rename ID REV NAME KEY | agent pin ID REV true|false KEY
  branchraft plan shipping|status|dispatch|pause|resume KEY
  branchraft plan approve PLAN REV KEY | plan cancel|freeze|approve_child|revoke TASK KEY
  branchraft plan route TASK [balanced|quality|economy [PROFILE|- [CAP_USD_MICROS]]] KEY
  branchraft plan configure TASK balanced|quality|economy [PROFILE|- [CAP_USD_MICROS]] KEY
  branchraft plan route|configure TASK json KEY  (one preference JSON on stdin)
  branchraft plan receipt RUN KEY | plan costs [FROM UNTIL] KEY
  branchraft plan charge KEY  (one billing record JSON on stdin)
  branchraft plan delivery inspect|initialize|sample|verify KEY
  branchraft plan delivery choose before|after CANDIDATE DIGEST KEY
  branchraft plan delivery repair|approve|promote|automate CANDIDATE DIGEST KEY
  branchraft plan delivery automation on|off KEY
  branchraft plan suggest TASK KEY  (one draft JSON on stdin)
  branchraft plan review OFFSET KEY | plan briefing TASK PAGE KEY
  branchraft plan decide NAME REV approve|reject|supersede|forget KEY
  branchraft plan purge_preview KEY  (read-only retention counts and run IDs)
  branchraft plan handoff TASK KEY  (local Markdown preview)
  branchraft mcp TASK [reader]  (MCP over stdio, running task only)
  branchraft submit TASK KEY
  branchraft run TASK AGENT managed|interactive KEY [REV]
  branchraft usage RUN GENERATION
  branchraft stop RUN GENERATION KEY | console RUN GENERATION
  branchraft rpc  (one v1 JSON request per line, automatic hello)";

fn connect(path: &Path) -> io::Result<UnixStream> {
    local::socket(path)?;
    let stream = UnixStream::connect(path)?;
    local::verify_peer(&stream)?;
    stream.set_read_timeout(Some(Duration::from_secs(50)))?;
    stream.set_write_timeout(Some(Duration::from_secs(3)))?;
    Ok(stream)
}

fn client(home: &Path) -> io::Result<Client> {
    connect_host(home, None)
}

fn connect_host(home: &Path, secret: Option<String>) -> io::Result<Client> {
    let pair = Pairing::load(home)?;
    if pair.editor != secret.is_some() || secret.as_ref().is_some_and(|s| !pair.accepts(s)) {
        return Err(invalid());
    }
    let path = home.join("br.sock");
    let stream = match connect(&path) {
        Ok(s) => s,
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
            ) =>
        {
            let daemon = local::sibling("branchraftd")?;
            if local::fingerprint(&daemon)? != pair.daemon {
                return Err(invalid());
            }
            let mut child = Command::new(daemon)
                .env_clear()
                .env("BRANCHRAFT_HOME", home)
                .current_dir(home)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()?;
            let start = Instant::now();
            let stream = loop {
                if let Ok(s) = connect(&path) {
                    break s;
                }
                if start.elapsed() > Duration::from_secs(6)
                    || child.try_wait()?.is_some_and(|s| !s.success())
                {
                    return Err(invalid());
                }
                thread::sleep(Duration::from_millis(20));
            };
            // The daemon is designed to outlive the short-lived client. Reap
            // losing starters while a long-running client is still attached.
            thread::spawn(move || {
                let _ = child.wait();
            });
            stream
        }
        Err(e) => return Err(e),
    };
    let mut client = Client(BufReader::new(stream));
    let hello = Req::Hello {
        v: V1,
        id: id("hello")?,
        params: w::Hello {
            versions: vec![1],
            credential: secret.unwrap_or(pair.credential),
        },
    };
    match client.call(hello)? {
        Frame::Success(w::Success {
            result: Body::Negotiated(_),
            ..
        }) => Ok(client),
        _ => Err(invalid()),
    }
}

struct Client(BufReader<UnixStream>);
impl Client {
    fn call(&mut self, req: Req) -> io::Result<Frame> {
        let id = req.id().clone();
        local::send(self.0.get_mut(), &Frame::Request(req))?;
        let reply = local::receive(&mut self.0)?;
        match &reply {
            Frame::Success(ok) if ok.id == id => Ok(reply),
            Frame::Error(err) if err.id == id => Ok(reply),
            _ => Err(invalid()),
        }
    }
    fn terminal(&mut self, req: Req) -> io::Result<Terminal> {
        match self.call(req)? {
            Frame::Success(w::Success {
                result: Body::Terminal(t),
                ..
            }) => Ok(t),
            _ => Err(invalid()),
        }
    }
    fn print(&mut self, req: Req, editor: bool) -> io::Result<bool> {
        let stream = matches!(req, Req::Watch { .. });
        let mut reply = self.call(req)?;
        loop {
            let mut out = io::stdout().lock();
            local::send(&mut out, &reply)?;
            out.flush()?;
            if matches!(reply, Frame::Error(_)) {
                return Ok(false);
            }
            if !stream {
                return Ok(true);
            }
            self.0.get_ref().set_read_timeout(None)?;
            // A dedicated editor watch must also end if its host was killed.
            if editor && self.0.buffer().is_empty() {
                let stdin = io::stdin();
                let mut fds = [
                    PollFd::new(self.0.get_ref().as_fd(), PollFlags::POLLIN),
                    PollFd::new(stdin.as_fd(), PollFlags::POLLIN),
                ];
                poll(&mut fds, None::<u16>)?;
                if fds[1].revents() != Some(PollFlags::empty()) {
                    return Ok(true);
                }
            }
            reply = local::receive(&mut self.0)?;
        }
    }
}

fn id<T: TryFrom<String>>(s: &str) -> io::Result<T> {
    s.to_owned().try_into().map_err(|_| invalid())
}
fn revision(s: &str) -> io::Result<Revision> {
    s.parse().ok().and_then(Revision::new).ok_or_else(invalid)
}
fn target(run: &str, g: &str) -> io::Result<w::Target> {
    Ok(w::Target {
        run: id(run)?,
        generation: Generation::new(g.parse().map_err(|_| invalid())?).ok_or_else(invalid)?,
    })
}

fn command(args: &[&str]) -> io::Result<Req> {
    let (id_req, project) = (id("cli")?, id("p1")?);
    let empty = w::Empty {};
    let v = V1;
    Ok(match args {
        ["doctor"] => Req::Doctor {
            v,
            id: id_req,
            project,
            params: empty,
        },
        ["snapshot"] => Req::Snapshot {
            v,
            id: id_req,
            project,
            params: empty,
        },
        ["watch", after] => Req::Watch {
            v,
            id: id_req,
            project,
            params: w::Watch { after: id(after)? },
        },
        ["shutdown"] => Req::Shutdown {
            v,
            id: id_req,
            project,
            params: empty,
        },
        ["agent", "list"] => Req::List {
            v,
            id: id_req,
            project,
            params: empty,
        },
        ["agent", "create", agent, name, key] => Req::Create {
            v,
            id: id_req,
            project,
            key: id(key)?,
            params: w::NewAgent {
                agent: id(agent)?,
                name: name.to_string(),
            },
        },
        ["agent", "rename", agent, rev, name, key] => Req::Rename {
            v,
            id: id_req,
            project,
            key: id(key)?,
            params: w::RenameAgent {
                agent: id(agent)?,
                revision: revision(rev)?,
                name: name.to_string(),
            },
        },
        ["agent", "pin", agent, rev, pinned, key] => Req::Pin {
            v,
            id: id_req,
            project,
            key: id(key)?,
            params: w::PinAgent {
                agent: id(agent)?,
                revision: revision(rev)?,
                pinned: pinned.parse().map_err(|_| invalid())?,
            },
        },
        ["submit", task, key] => Req::Submit {
            v,
            id: id_req,
            project,
            key: id(key)?,
            params: w::Submit {
                task: id(task)?,
                revision: Revision::FIRST,
                plan: id("fixture")?,
            },
        },
        ["run", task, agent, mode, key, rest @ ..] if rest.len() <= 1 => Req::Launch {
            v,
            id: id_req,
            project,
            key: id(key)?,
            params: w::Launch {
                task: id(task)?,
                agent: id(agent)?,
                mode: match *mode {
                    "managed" => w::Mode::Managed,
                    "interactive" => w::Mode::Interactive,
                    _ => return Err(invalid()),
                },
                revision: revision(rest.first().copied().unwrap_or("3"))?,
            },
        },
        ["usage", run, g] => Req::Usage {
            v,
            id: id_req,
            project,
            params: target(run, g)?,
        },
        ["stop", run, g, key] => Req::Stop {
            v,
            id: id_req,
            project,
            key: id(key)?,
            params: target(run, g)?,
        },
        _ => return Err(invalid()),
    })
}

struct Restore(termios::Termios);
impl Drop for Restore {
    fn drop(&mut self) {
        let _ = termios::tcsetattr(io::stdin(), SetArg::TCSANOW, &self.0);
    }
}

fn console(client: &mut Client, target: w::Target) -> io::Result<()> {
    let input = io::stdin();
    if !input.is_terminal() || !io::stdout().is_terminal() {
        return Err(invalid());
    }
    let (v, project) = (V1, id::<branchraft_domain::ProjectId>("p1")?);
    let initial = client.terminal(Req::Attach {
        v,
        id: id("attach")?,
        project: project.clone(),
        params: target,
    })?;
    let Terminal::Redraw { ref viewer, .. } = initial else {
        return Err(invalid());
    };
    let viewer = viewer.clone();
    let params = w::View {
        viewer: viewer.clone(),
    };
    let Terminal::Focus { lease } = client.terminal(Req::Focus {
        v,
        id: id("focus")?,
        project: project.clone(),
        params: params.clone(),
    })?
    else {
        return Err(invalid());
    };
    let restore = Restore(termios::tcgetattr(&input)?);
    let mut raw = restore.0.clone();
    termios::cfmakeraw(&mut raw);
    termios::tcsetattr(&input, SetArg::TCSANOW, &raw)?;
    let mut output = io::stdout().lock();
    let mut part = initial;
    let mut last_size = None;
    let mut seq = 1u64;
    loop {
        let mut pause = 0u16;
        match part {
            Terminal::Redraw { text, .. } => {
                write!(output, "\x1b[2J\x1b[H{}", text.replace('\n', "\r\n"))?
            }
            Terminal::Output { bytes, .. } => {
                output.write_all(&STANDARD.decode(bytes).map_err(|_| invalid())?)?
            }
            Terminal::Idle { closed: true } => break,
            Terminal::Idle { closed: false } => pause = 24,
            _ => return Err(invalid()),
        }
        output.flush()?;
        let size = rustix::termios::tcgetwinsize(&input)?;
        let next = (size.ws_col.clamp(2, 180), size.ws_row.clamp(2, 60));
        if last_size != Some(next) {
            client.terminal(Req::Resize {
                v,
                id: id("resize")?,
                project: project.clone(),
                params: w::Resize {
                    viewer: viewer.clone(),
                    lease: lease.clone(),
                    cols: next.0,
                    rows: next.1,
                },
            })?;
            last_size = Some(next)
        }
        let mut fds = [PollFd::new(input.as_fd(), PollFlags::POLLIN)];
        if poll(&mut fds, pause)? > 0 {
            let mut buf = [0u8; 4096];
            let n = input.lock().read(&mut buf)?;
            if n == 0 || buf[..n].contains(&29) {
                break;
            }
            let mut suffix = &buf[..n];
            while !suffix.is_empty() {
                let chunk = w::Input {
                    viewer: viewer.clone(),
                    lease: lease.clone(),
                    seq: id(&seq.to_string())?,
                    bytes: STANDARD.encode(suffix),
                };
                let Terminal::Written { accepted } = client.terminal(Req::Input {
                    v,
                    id: id("input")?,
                    project: project.clone(),
                    params: chunk,
                })?
                else {
                    return Err(invalid());
                };
                if accepted == 0 || accepted as usize > suffix.len() {
                    return Err(invalid());
                }
                suffix = &suffix[accepted as usize..];
                seq += 1;
            }
        }
        part = client.terminal(Req::Poll {
            v,
            id: id("poll")?,
            project: project.clone(),
            params: params.clone(),
        })?;
    }
    client.terminal(Req::Detach {
        v,
        id: id("detach")?,
        project,
        params,
    })?;
    Ok(())
}

fn delivery(args: &[&str]) -> io::Result<branchraft_domain::delivery::DeliveryAction> {
    use branchraft_domain::delivery::{DeliveryAction::*, ShippingPolicy};
    Ok(match args {
        ["inspect"] => Inspect,
        ["initialize"] => Initialize,
        ["sample"] => Sample,
        ["verify"] => Verify,
        ["automation", s] => Automation {
            enabled: match *s {
                "on" => true,
                "off" => false,
                _ => return Err(invalid()),
            },
        },
        ["choose", s, c, d] => Choose {
            policy: match *s {
                "before" => ShippingPolicy::Before,
                "after" => ShippingPolicy::After,
                _ => return Err(invalid()),
            },
            candidate: (*c).into(),
            digest: (*d).into(),
        },
        [action, c, d] => {
            let (candidate, digest) = ((*c).to_owned(), (*d).to_owned());
            match *action {
                "repair" => Repair { candidate, digest },
                "approve" => Approve { candidate, digest },
                "promote" => Promote { candidate, digest },
                "automate" => Automate { candidate, digest },
                _ => return Err(invalid()),
            }
        }
        _ => return Err(invalid()),
    })
}

fn plan_input() -> io::Result<Vec<u8>> {
    let mut bytes = vec![];
    io::stdin().take(16385).read_to_end(&mut bytes)?;
    if bytes.len() > 16384 {
        return Err(invalid());
    }
    Ok(bytes)
}

fn preference(args: &[&str]) -> io::Result<Box<branchraft_domain::accounting::Preference>> {
    use branchraft_domain::accounting::{Policy, Preference};
    if args == ["json"] {
        return serde_json::from_slice(&plan_input()?).map_err(|_| invalid());
    }
    if args.len() > 3 {
        return Err(invalid());
    }
    let policy = match args.first().copied() {
        Some("balanced") => Policy::Balanced,
        Some("quality") => Policy::Quality,
        Some("economy") => Policy::Economy,
        _ => return Err(invalid()),
    };
    let pin = match args.get(1).copied() {
        None | Some("-") => None,
        Some(s) => Some(id(s)?),
    };
    let cap_usd_micros = args.get(2).map(|s| id(s)).transpose()?;
    Ok(Box::new(Preference {
        policy,
        pin,
        cap_usd_micros,
        ..Default::default()
    }))
}

fn plan(home: &Path, args: &[&str]) -> io::Result<bool> {
    use w::PlanAction::*;
    let (key, parts) = args.split_last().ok_or_else(invalid)?;
    let action = match parts {
        ["delivery", args @ ..] => Delivery {
            command: delivery(args)?,
        },
        ["route", t] => Route {
            task: id(t)?,
            preference: None,
        },
        ["route", t, settings @ ..] => Route {
            task: id(t)?,
            preference: Some(preference(settings)?),
        },
        ["configure", t, settings @ ..] => Configure {
            task: id(t)?,
            preference: preference(settings)?,
        },
        ["receipt", r] => RouteReceipt { run: id(r)? },
        ["costs"] => Costs {
            period: Default::default(),
        },
        ["costs", a, b] => Costs {
            period: branchraft_domain::accounting::Interval {
                from: a.parse().map_err(|_| invalid())?,
                until: b.parse().map_err(|_| invalid())?,
            },
        },
        ["charge"] => Charge {
            charge: serde_json::from_slice(&plan_input()?).map_err(|_| invalid())?,
        },
        ["purge_preview"] => PurgePreview,
        ["suggest", t] => {
            let bytes = plan_input()?;
            Suggest {
                task: id(t)?,
                draft: serde_json::from_slice(&bytes).map_err(|_| invalid())?,
            }
        }
        ["review", n] => ReviewMemory {
            offset: n.parse().map_err(|_| invalid())?,
        },
        ["decide", name, n, v] => Decide {
            name: (*name).into(),
            revision: Revision::new(n.parse().map_err(|_| invalid())?).ok_or_else(invalid)?,
            verdict: match *v {
                "approve" => branchraft_domain::memory::Verdict::Approve,
                "reject" => branchraft_domain::memory::Verdict::Reject,
                "supersede" => branchraft_domain::memory::Verdict::Supersede,
                "forget" => branchraft_domain::memory::Verdict::Forget,
                _ => return Err(invalid()),
            },
        },
        ["briefing", t, n] => Briefing {
            task: id(t)?,
            page: n.parse().map_err(|_| invalid())?,
        },
        ["handoff", t] => Handoff { task: id(t)? },
        ["shipping"] => Shipping,
        ["status"] => Status,
        ["dispatch"] => Dispatch,
        ["pause"] => Pause,
        ["resume"] => Resume,
        ["approve", p, rev] => Approve {
            plan: id(p)?,
            revision: Revision::new(rev.parse().map_err(|_| invalid())?).ok_or_else(invalid)?,
        },
        ["cancel", t] => Cancel { task: id(t)? },
        ["freeze", t] => Freeze { task: id(t)? },
        ["approve_child", t] => ApproveChild { task: id(t)? },
        ["revoke", t] => Revoke { task: id(t)? },
        _ => return Err(invalid()),
    };
    let preview = matches!(action, Handoff { .. });
    let request = Req::Plan {
        v: V1,
        id: id("plan")?,
        project: id("p1")?,
        key: id(key)?,
        params: Box::new(action),
    };
    let mut client = client(home)?;
    if preview {
        match client.call(request)? {
            Frame::Success(w::Success {
                result: Body::Coordination(w::Coordination::Handoff { markdown }),
                ..
            }) => {
                io::stdout().lock().write_all(markdown.as_bytes())?;
                Ok(true)
            }
            _ => Err(invalid()),
        }
    } else {
        client.print(request, false)
    }
}

fn bridge(home: &Path, task: &str, reader: bool) -> io::Result<bool> {
    use std::os::unix::process::CommandExt;
    let request = Req::Plan {
        v: V1,
        id: id("bridge")?,
        project: id("p1")?,
        key: id(&local::random_id()?)?,
        params: Box::new(w::PlanAction::Grant {
            task: id(task)?,
            reader,
        }),
    };
    let Frame::Success(w::Success {
        result: Body::Coordination(w::Coordination::Grant { credential }),
        ..
    }) = client(home)?.call(request)?
    else {
        return Err(invalid());
    };
    Err(Command::new(local::sibling("branchraft-mcp")?)
        .env_clear()
        .current_dir(home)
        .env("BRANCHRAFT_HOME", home)
        .env("BRANCHRAFT_GRANT", credential)
        .exec())
}

fn run() -> io::Result<bool> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    if matches!(args.as_slice(), [] | ["--help"]) {
        println!("{HELP}");
        return Ok(true);
    }
    if args == ["pair"] {
        Pairing::create(&local::home(true)?)?;
        println!("Paired the local fixture binaries. No external providers are enabled.");
        return Ok(true);
    }
    let editor = matches!(args.as_slice(), ["editor-pair"] | ["editor-rpc"]);
    let secret = if editor {
        let mut bytes = [0; 64];
        io::stdin().lock().read_exact(&mut bytes)?;
        Some(String::from_utf8(bytes.to_vec()).map_err(|_| invalid())?)
    } else {
        None
    };
    if args == ["editor-pair"] {
        Pairing::create_editor(&local::home(true)?, secret.as_deref().ok_or_else(invalid)?)?;
        return Ok(true);
    }
    let home = local::home(false)?;
    match args.as_slice() {
        ["plan", rest @ ..] => plan(&home, rest),
        ["mcp", task] => bridge(&home, task, false),
        ["mcp", task, "reader"] => bridge(&home, task, true),
        ["rpc"] | ["editor-rpc"] => {
            let mut c = connect_host(&home, secret)?;
            let mut stdin = io::stdin().lock();
            while !stdin.fill_buf()?.is_empty() {
                let Frame::Request(req) = local::receive(&mut stdin)? else {
                    return Err(invalid());
                };
                if matches!(req, Req::Hello { .. }) {
                    return Err(invalid());
                }
                c.print(req, editor)?;
            }
            Ok(true)
        }
        ["console", run, g] => {
            let target = target(run, g)?;
            console(&mut client(&home)?, target)?;
            Ok(true)
        }
        _ => {
            let req = command(&args)?;
            client(&home)?.print(req, false)
        }
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(_) => {
            eprintln!(
                "Branchraft request failed. Check arguments, private home, paired builds and daemon availability. See branchraft --help."
            );
            ExitCode::FAILURE
        }
    }
}
