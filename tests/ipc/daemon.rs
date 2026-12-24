//! Real process/socket tests. Only invoke trusted, local Cargo-built binaries.
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value as V, json};
use std::{
    fs::{self, File},
    io::{BufRead, BufReader, Read, Write},
    os::unix::{
        fs::{PermissionsExt, symlink},
        net::UnixStream,
    },
    path::{Path, PathBuf},
    process::{Child, Command, Output, Stdio},
    sync::{Arc, Barrier, Once},
    thread,
    time::{Duration, Instant},
};
use tempfile::TempDir;

const CLI: &str = env!("CARGO_BIN_EXE_branchraft");
const TIMEOUT: Duration = Duration::from_secs(12);

fn prepare() {
    static BUILD: Once = Once::new();
    BUILD.call_once(|| {
        let status = Command::new(env!("CARGO"))
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .args([
                "build",
                "--locked",
                "--offline",
                "--bins",
                "-p",
                "branchraft-daemon",
                "-p",
                "branchraft-mcp",
                "-p",
                "branchraft-fixture-cli",
            ])
            .status()
            .unwrap();
        assert!(status.success())
    })
}
fn until(mut check: impl FnMut() -> bool) {
    let start = Instant::now();
    while !check() {
        assert!(start.elapsed() < TIMEOUT, "condition timed out");
        thread::sleep(Duration::from_millis(20));
    }
}
fn cmd(home: &Path, program: &Path) -> Command {
    let mut c = Command::new(program);
    c.env_clear()
        .env("BRANCHRAFT_HOME", home)
        .current_dir(home)
        .stdin(Stdio::null());
    c
}
fn cli(home: &Path, args: &str) -> Output {
    cmd(home, Path::new(CLI))
        .args(args.split_whitespace())
        .output()
        .unwrap()
}
fn ok(home: &Path, args: &str) -> V {
    let out = cli(home, args);
    assert!(
        out.status.success(),
        "CLI {args} rejected: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice::<V>(&out.stdout).unwrap()["result"].clone()
}

struct Home {
    root: TempDir,
    daemon: Option<Child>,
}
impl Home {
    fn paired() -> Self {
        prepare();
        let base = std::env::var_os("BRANCHRAFT_TEST_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                if cfg!(target_os = "macos") {
                    "/private/tmp".into()
                } else {
                    "/tmp".into()
                }
            });
        let root = tempfile::Builder::new()
            .prefix("br-")
            .tempdir_in(base)
            .unwrap();
        fs::set_permissions(root.path(), fs::Permissions::from_mode(0o700)).unwrap();
        assert!(cli(root.path(), "pair").status.success());
        Self { root, daemon: None }
    }
    fn new() -> Self {
        let mut h = Self::paired();
        h.start();
        h
    }
    fn path(&self) -> &Path {
        self.root.path()
    }
    fn socket(&self) -> PathBuf {
        self.path().join("br.sock")
    }
    fn start(&mut self) {
        let binary = Path::new(CLI).with_file_name("branchraftd");
        let mut child = cmd(self.path(), &binary).spawn().unwrap();
        until(|| {
            assert!(child.try_wait().unwrap().is_none(), "daemon exited early");
            UnixStream::connect(self.socket()).is_ok()
        });
        self.daemon = Some(child)
    }
    fn crash(&mut self) {
        let mut child = self.daemon.take().unwrap();
        child.kill().unwrap();
        child.wait().unwrap();
    }
    fn raw(&self) -> Peer {
        let s = UnixStream::connect(self.socket()).unwrap();
        s.set_read_timeout(Some(TIMEOUT)).unwrap();
        s.set_write_timeout(Some(TIMEOUT)).unwrap();
        Peer(BufReader::new(s))
    }
    fn hello(&self) -> V {
        let token = branchraft_wire::local::Pairing::load(self.path())
            .unwrap()
            .credential;
        json!({"id":"hi","v":1,"method":"hello","params":{"credential":token,"versions":[1]}})
    }
    fn peer(&self) -> Peer {
        let mut c = self.raw();
        assert_eq!(c.request(self.hello())["result"]["version"], 1);
        c
    }
    fn seed(&self, name: &str) -> V {
        let dir = self.path();
        ok(dir, &format!("agent create {name} Agent agent_{name}"));
        ok(dir, &format!("submit t{name} task_{name}"));
        ok(dir, &format!("run t{name} {name} interactive start_{name}"))
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        if let Some(mut child) = self.daemon.take() {
            if child.try_wait().ok().flatten().is_none() {
                let _ = child.kill();
            }
            let _ = child.wait();
        } else if UnixStream::connect(self.socket()).is_ok() {
            let _ = cmd(self.path(), Path::new(CLI)).arg("shutdown").output();
        }
    }
}
struct Peer(BufReader<UnixStream>);
impl Peer {
    fn send(&mut self, value: V) {
        writeln!(self.0.get_mut(), "{value}").unwrap()
    }
    fn next(&mut self) -> V {
        let mut line = String::new();
        assert!(self.0.read_line(&mut line).unwrap() > 0, "missing response");
        serde_json::from_str(&line).unwrap()
    }
    fn request(&mut self, value: V) -> V {
        self.send(value);
        self.next()
    }
    fn call(&mut self, method: &str, params: V) -> V {
        self.request(json!({"v":1,"id":"c","project":"p1","method":method,"params":params}))
    }
    fn attach(&mut self, run: &V) -> V {
        let r = self.call(
            "term.attach",
            json!({"run":run["run"],"generation":run["generation"]}),
        );
        assert_eq!(r["result"]["kind"], "redraw");
        assert_eq!(r["result"]["partial"], true);
        r["result"].clone()
    }
    fn focus(&mut self, view: &V) -> V {
        let r = self.call("term.focus", json!({"viewer":view["viewer"]}));
        assert!(r["result"]["lease"].is_string());
        r["result"]["lease"].clone()
    }
    fn input(&mut self, view: &V, lease: &V, seq: &str, text: &str) -> V {
        self.call(
            "term.input",
            json!({"viewer":view["viewer"],"lease":lease,"seq":seq,"bytes":STANDARD.encode(text)}),
        )
    }
    fn see(&mut self, view: &V, text: &str) {
        let mut output = view["text"].as_str().unwrap().as_bytes().to_vec();
        until(|| {
            if String::from_utf8_lossy(&output).contains(text) {
                return true;
            }
            let v = self.call("term.poll", json!({"viewer":view["viewer"]}));
            if let Some(bytes) = v["result"]["bytes"].as_str() {
                output.extend(STANDARD.decode(bytes).unwrap());
            }
            false
        })
    }
}
fn mutation(method: &str, key: &str, params: V) -> V {
    json!({"v":1,"id":"m","method":method,"key":key,"project":"p1","params":params})
}

#[test]
fn simultaneous_clients_elect_one_daemon_and_one_mutation() {
    let home = Home::paired();
    let gate = Arc::new(Barrier::new(2));
    let clients = [0, 1].map(|_| {
        let path = home.path().to_owned();
        let gate = gate.clone();
        thread::spawn(move || {
            gate.wait();
            let doctor = ok(&path, "doctor");
            let agent = ok(&path, "agent create a Alpha create");
            (doctor["instance"].clone(), agent)
        })
    });
    let [a, b] = clients.map(|client| client.join().unwrap());
    assert!(a.0.is_string());
    assert_eq!(a, b);
    assert_eq!(ok(home.path(), "snapshot")["cursor"], "1");
    assert_eq!(
        home.socket().metadata().unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(
        home.path()
            .join("host.pair")
            .metadata()
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    assert_eq!(ok(home.path(), "doctor")["liveProviders"], false);
    assert_eq!(ok(home.path(), "shutdown")["shutdown"], true);
    until(|| !home.socket().exists());
}

#[test]
fn lost_reply_replays_once_then_tails_live_with_revision_checks() {
    let home = Home::new();
    let mut old = home.peer();
    let create = mutation(
        "agent.create",
        "create",
        json!({"agent":"a","name":"Alpha"}),
    );
    old.send(create.clone());
    drop(old);
    let mut c = home.peer();
    until(|| c.call("project.snapshot", json!({}))["result"]["cursor"] == "1");
    assert_eq!(c.request(create)["result"]["revision"], 1);
    let mut watch = home.peer();
    assert_eq!(
        watch.call("project.watch", json!({"after":"0"}))["result"]["watching"],
        "0"
    );
    assert_eq!(watch.next()["seq"], "1");
    assert_eq!(
        c.request(mutation(
            "agent.create",
            "create",
            json!({"agent":"a","name":"Beta"})
        ))["error"]["code"],
        "key_conflict"
    );
    ok(home.path(), "agent rename a 1 Beta rename");
    let rename = watch.next();
    assert_eq!(rename["data"]["name"], "Beta");
    assert_eq!(rename["seq"], "2");
    let stale = c.request(mutation(
        "agent.pin",
        "pin",
        json!({"agent":"a","revision":1,"pinned":true}),
    ));
    assert_eq!(stale["error"]["code"], "stale_revision");
    assert_eq!(stale["error"]["currentRevision"], 2);
    ok(home.path(), "agent pin a 2 true pin");
    assert_eq!(watch.next()["seq"], "3");
    assert_eq!(ok(home.path(), "agent list")["agents"][0]["pinned"], true);
    assert_eq!(
        home.peer().call("project.watch", json!({"after":"99"}))["error"]["code"],
        "resync_required"
    );
    let mut resumed = home.peer();
    resumed.call("project.watch", json!({"after":"2"}));
    assert_eq!(resumed.next()["seq"], "3");
}

#[test]
fn lagging_watch_requires_a_fresh_snapshot_before_tailing() {
    let home = Home::new();
    let mut client = home.peer();
    ok(home.path(), "agent create a Alpha create");
    for previous in 1..=256 {
        let reply = client.request(mutation(
            "agent.rename",
            &format!("rename{previous}"),
            json!({
                "agent":"a","name":format!("Agent {previous}"),"revision":previous
            }),
        ));
        assert_eq!(reply["result"]["revision"], previous + 1);
    }
    let rejected = home.peer().call("project.watch", json!({"after":"0"}));
    assert_eq!(rejected["error"]["code"], "resync_required");
    let snapshot = client.call("project.snapshot", json!({}));
    assert_eq!(snapshot["result"]["cursor"], "257");
    assert_eq!(snapshot["result"]["agents"][0]["name"], "Agent 256");
    let mut resumed = home.peer();
    let ack = resumed.call(
        "project.watch",
        json!({"after":snapshot["result"]["cursor"]}),
    );
    assert_eq!(ack["result"]["watching"], "257");
    ok(home.path(), "agent pin a 257 true pin");
    let event = resumed.next();
    assert_eq!(event["seq"], "258");
    assert_eq!(event["data"]["pinned"], true);
}

#[test]
fn managed_exit_persists_across_restart_and_retry() {
    let mut home = Home::new();
    ok(home.path(), "agent create a Test agent");
    ok(home.path(), "submit t submit");
    let mut c = home.peer();
    let launch = mutation(
        "run.start",
        "once",
        json!({"task":"t","agent":"a","revision":3,"mode":"managed"}),
    );
    let answer = c.request(launch.clone());
    assert_eq!(answer["result"]["state"], "preparing");
    until(|| c.call("project.snapshot", json!({}))["result"]["runs"][0]["state"] == "exited");
    home.crash();
    home.start();
    let mut next = home.peer();
    assert_eq!(next.request(launch.clone()), answer);
    let mut different = launch;
    different["params"]["mode"] = json!("interactive");
    assert_eq!(next.request(different)["error"]["code"], "key_conflict");
    let s = ok(home.path(), "snapshot");
    assert_eq!(s["runs"].as_array().unwrap().len(), 1);
    assert_eq!(s["cursor"], "6");
    let target = json!({"run":s["runs"][0]["run"],"generation":1});
    let usage = next.call("run.usage", target.clone());
    assert_eq!(usage["result"]["records"], 1);
    assert_eq!(usage["result"]["source"], "fixture");
    assert_eq!(usage["result"]["inputTokens"], "8");
    assert_eq!(usage["result"]["outputTokens"], "3");
    assert_eq!(usage["result"]["incomplete"], false);
    assert_eq!(usage["result"]["estimateUsdMicros"], V::Null);
    assert_eq!(
        next.call(
            "run.usage",
            json!({"run":s["runs"][0]["run"],"generation":2})
        )["error"]["code"],
        "invalid_params"
    );
    let output = next.call("run.output", target);
    let lines = output["result"]["lines"].as_array().unwrap();
    assert_eq!(lines.first().unwrap(), "Fixture started");
    assert_eq!(lines.last().unwrap(), "Fixture reported success");
    assert!(
        lines
            .iter()
            .any(|s| s.as_str().unwrap().contains("8 input"))
    );
    assert_eq!(
        next.call(
            "run.output",
            json!({"run":s["runs"][0]["run"],"generation":2})
        )["error"]["code"],
        "invalid_params"
    );
    assert_eq!(s["runs"][0]["released"], true);
    assert_eq!(s["tasks"][0]["state"], "blocked");
}

#[test]
fn two_ptys_transfer_focus_resize_and_detach_across_connections() {
    let home = Home::new();
    let a = home.seed("a");
    let b = home.seed("b");
    let (mut one, mut two, mut other) = (home.peer(), home.peer(), home.peer());
    let x = one.attach(&a);
    let y = two.attach(&a);
    let z = other.attach(&b);
    one.see(&x, "ready");
    other.see(&z, "ready");
    let old = one.focus(&x);
    let second = other.focus(&z);
    assert_eq!(
        other.input(&x, &old, "1", "denied\n")["error"]["code"],
        "unauthorized"
    );
    assert_eq!(one.input(&x, &old, "1", "界\n")["result"]["accepted"], 4);
    two.see(&y, "echo 界");
    assert_eq!(
        one.input(&x, &old, "1", "again\n")["error"]["code"],
        "invalid_params"
    );
    let lease = two.focus(&y);
    assert_eq!(
        one.input(&x, &old, "2", "denied\n")["error"]["code"],
        "unauthorized"
    );
    let resize = two.call(
        "term.resize",
        json!({"viewer":y["viewer"],"lease":lease,"cols":94,"rows":27}),
    );
    assert_eq!(resize["result"]["kind"], "ack");
    two.input(&y, &lease, "1", "size\ndelay\n");
    one.see(&x, "size 94x27");
    drop(one);
    assert_eq!(
        two.call("term.detach", json!({"viewer":y["viewer"]}))["result"]["kind"],
        "ack"
    );
    drop(two);
    other.input(&z, &second, "1", "green\n");
    other.see(&z, "echo green");
    let mut re = home.peer();
    let fresh = re.attach(&a);
    re.see(&fresh, "continued");
    assert!(!fresh["text"].as_str().unwrap().contains("green"));
    assert_eq!(
        re.input(&fresh, &lease, "2", "stale\n")["error"]["code"],
        "unauthorized"
    );
    for (run, key) in [(a, "stop_a"), (b, "stop_b")] {
        let cmd = format!("stop {} 1 {key}", run["run"].as_str().unwrap());
        let receipt = ok(home.path(), &cmd);
        assert_eq!(receipt["state"], "stopping");
        assert_eq!(ok(home.path(), &cmd), receipt);
    }
    until(|| re.call("doctor", json!({}))["result"]["active"] == 0);
    assert!(
        ok(home.path(), "snapshot")["runs"]
            .as_array()
            .unwrap()
            .iter()
            .all(|j| j["state"] == "cancelled" && j["released"] == true)
    );
}

#[test]
fn crash_quarantines_uncertain_writer_until_lease_is_free() {
    let mut home = Home::new();
    let a = home.seed("a");
    let mut client = home.peer();
    let view = client.attach(&a);
    client.see(&view, "ready");
    let path = home.path().join("scratch").join(a["run"].as_str().unwrap());
    let marker = path.join("draft");
    fs::write(&marker, b"keep").unwrap();
    let owner = File::options()
        .write(true)
        .open(path.join("writer.lock"))
        .unwrap();
    assert!(owner.try_lock().is_err());
    home.crash();
    // Hold the same kernel lock across restart to model a surviving writer.
    until(|| owner.try_lock().is_ok());
    home.start();
    let mut re = home.peer();
    let s = re.call("project.snapshot", json!({}));
    assert_eq!(s["result"]["needsRecovery"], true);
    assert_eq!(s["result"]["runs"][0]["state"], "interrupted");
    assert_eq!(s["result"]["runs"][0]["released"], false);
    let pending = mutation(
        "task.submit",
        "new",
        json!({"task":"new","plan":"fixture","revision":1}),
    );
    assert_eq!(re.request(pending.clone())["error"]["code"], "interrupted");
    assert_eq!(ok(home.path(), "run ta a interactive start_a"), a);
    drop(owner);
    until(|| re.call("project.snapshot", json!({}))["result"]["needsRecovery"] == false);
    assert!(path.join("revoked").is_file());
    assert_eq!(re.request(pending)["result"]["state"], "queued");
    assert_eq!(fs::read(marker).unwrap(), b"keep");
    let s = ok(home.path(), "snapshot");
    assert_eq!(s["runs"].as_array().unwrap().len(), 1);
    assert_eq!(s["runs"][0]["state"], "interrupted");
    assert_eq!(s["runs"][0]["released"], true);
}

#[test]
fn missing_or_substituted_lock_cannot_release_an_interrupted_writer() {
    let mut home = Home::new();
    let run = home.seed("a");
    let mut peer = home.peer();
    let view = peer.attach(&run);
    peer.see(&view, "ready");
    let dir = home
        .path()
        .join("scratch")
        .join(run["run"].as_str().unwrap());
    let lock = dir.join("writer.lock");
    let original = dir.join("saved.lock");
    home.crash();
    fs::rename(&lock, &original).unwrap();
    home.start();
    let check = || {
        let snapshot = ok(home.path(), "snapshot");
        assert_eq!(snapshot["needsRecovery"], true);
        assert_eq!(snapshot["runs"][0]["state"], "interrupted");
        assert_eq!(snapshot["runs"][0]["released"], false);
        assert!(!dir.join("revoked").exists());
    };
    check();
    assert!(!lock.exists());
    fs::copy(&original, &lock).unwrap();
    thread::sleep(Duration::from_millis(500));
    check();
    fs::rename(&original, &lock).unwrap();
    until(|| ok(home.path(), "snapshot")["needsRecovery"] == false);
    assert!(dir.join("revoked").is_file());
}

#[test]
fn unauthorized_malformed_and_oversized_frames_fail_closed() {
    let home = Home::new();
    let mut bad = home.hello();
    bad["params"]["credential"] = json!("sensitive-test-canary");
    let denied = home.raw().request(bad);
    assert_eq!(denied["error"]["code"], "unauthorized");
    assert!(!denied.to_string().contains("canary"));
    let mut wrong = home.hello();
    wrong["params"]["versions"] = json!([2]);
    assert_eq!(
        home.raw().request(wrong)["error"]["code"],
        "version_mismatch"
    );
    assert_eq!(
        home.raw().call("doctor", json!({}))["error"]["code"],
        "unauthorized"
    );
    let mut c = home.peer();
    assert_eq!(
        c.request(
            json!({"v":1,"id":"r","method":"project.snapshot","project":"other","params":{}})
        )["error"]["code"],
        "unauthorized"
    );
    for frame in [b"{bad}\n".to_vec(),b"\xff\n".to_vec(),b"{\"id\":\"z\",\"id\":\"r\",\"v\":1,\"method\":\"doctor\",\"project\":\"p1\",\"params\":{}}\n".to_vec(),
        b"{\"id\":\"z\",\"v\":1,\"method\":\"project.open\",\"project\":\"p1\",\"params\":{\"path\":\"../\"}}\n".to_vec(),vec![b'x';1048577]]{
        let mut c=home.peer();
        let _=c.0.get_mut().write_all(&frame);
        match c.0.read(&mut [0;32]){
            Ok(0)=>{},
            Err(e) if e.kind()==std::io::ErrorKind::ConnectionReset=>{},
            other=>panic!("malformed input was not disconnected {other:?}"),
        }
    }
    for name in ["<b>bad</b>", "escape\u{1b}"] {
        let reply = home.peer().request(mutation(
            "agent.create",
            "id",
            json!({"agent":"a","name":name}),
        ));
        assert_eq!(reply["error"]["code"], "invalid_params");
    }
    assert_eq!(ok(home.path(), "snapshot")["cursor"], "0");
}

#[test]
fn refuse_foreign_files_symlinks_and_public_homes() {
    let h = Home::paired();
    let socket = h.socket();
    let target = h.path().join("keep");
    fs::write(&target, "untouched").unwrap();
    symlink(&target, &socket).unwrap();
    assert!(!cli(h.path(), "doctor").status.success());
    assert_eq!(fs::read_to_string(&target).unwrap(), "untouched");
    fs::remove_file(&socket).unwrap();
    fs::set_permissions(h.path(), fs::Permissions::from_mode(0o755)).unwrap();
    assert!(!cli(h.path(), "doctor").status.success());
    assert!(!socket.exists());
}

#[test]
fn cli_console_forwards_unicode_and_restores_the_tty_on_detach() {
    use nix::{
        poll::{PollFd, PollFlags, poll},
        pty::{Winsize, openpty},
        sys::termios::tcgetattr,
    };
    use std::os::fd::AsFd;
    let home = Home::new();
    let run = home.seed("a");
    let id = run["run"].as_str().unwrap();
    let size = Winsize {
        ws_row: 24,
        ws_col: 80,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    let pty = openpty(Some(&size), None).unwrap();
    let mut terminal = File::from(pty.master);
    let flags = tcgetattr(&pty.slave).unwrap();
    let mut console = cmd(home.path(), Path::new(CLI))
        .args(["console", id, "1"])
        .stdin(pty.slave.try_clone().unwrap())
        .stdout(pty.slave.try_clone().unwrap())
        .spawn()
        .unwrap();
    fn see(terminal: &mut File, expected: &str) {
        let mut display = Vec::new();
        until(|| {
            let mut buf = [0; 4096];
            let mut fds = [PollFd::new(terminal.as_fd(), PollFlags::POLLIN)];
            if poll(&mut fds, 50u16).unwrap() > 0 {
                let n = terminal.read(&mut buf).unwrap();
                display.extend_from_slice(&buf[..n]);
            }
            String::from_utf8_lossy(&display).contains(expected)
        });
    }
    see(&mut terminal, "ready");
    terminal.write_all("hello 界\n".as_bytes()).unwrap();
    see(&mut terminal, "echo hello 界");
    terminal.write_all(&[29]).unwrap();
    until(|| console.try_wait().unwrap().is_some());
    assert!(console.wait().unwrap().success());
    let restored = tcgetattr(&pty.slave).unwrap();
    // Darwin sets PENDIN while switching back to canonical input.
    use nix::sys::termios::LocalFlags;
    assert_eq!(
        restored.local_flags - LocalFlags::PENDIN,
        flags.local_flags - LocalFlags::PENDIN
    );
    assert_eq!(restored.input_flags, flags.input_flags);
    assert_eq!(restored.output_flags, flags.output_flags);
    assert_eq!(restored.control_flags, flags.control_flags);
    assert_eq!(restored.control_chars, flags.control_chars);
    assert_eq!(ok(home.path(), "snapshot")["runs"][0]["state"], "running");
    ok(home.path(), &format!("stop {id} 1 stop_console"));
    until(|| ok(home.path(), "doctor")["active"] == 0);
}

fn bridge_calls(home: &Home, task: &str, tools: &[V]) -> Vec<V> {
    let mut child = cmd(home.path(), Path::new(CLI))
        .args(["mcp", task])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    for request in [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","clientInfo":{"name":"fixture","version":"1"},"capabilities":{}}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}),
    ] {
        writeln!(input, "{request}").unwrap();
    }
    for (i, t) in tools.iter().enumerate() {
        let frame = json!({"jsonrpc":"2.0","id":i+3,"method":"tools/call","params":t});
        writeln!(input, "{frame}").unwrap();
    }
    drop(input);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let rows: Vec<V> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(rows.len(), tools.len() + 2);
    assert_eq!(rows[0]["result"]["serverInfo"]["name"], "branchraft-mcp");
    assert!(
        rows[1]["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["name"] == "send_message")
    );
    rows.into_iter().skip(2).collect()
}

#[test]
fn planning_bridges_deliver_once_over_stdio_and_deny_host_commands() {
    let h = Home::new();
    for args in [
        "plan shipping p",
        "plan approve shipping-v1 1 a",
        "plan dispatch d1",
        "plan dispatch d2",
    ] {
        ok(h.path(), args);
    }
    let send = json!({"name":"send_message","arguments":{"recipient":"quote","text":"compare totals","key":"same"}});
    let replies = bridge_calls(
        &h,
        "cart",
        &[
            send.clone(),
            send,
            json!({"name":"plan.approve","arguments":{}}),
            json!({"name":"read_inbox","arguments":{"run":"quote"}}),
            json!({"name":"term.input","arguments":{"data":"untrusted"}}),
        ],
    );
    assert_eq!(replies[0]["result"], replies[1]["result"]);
    assert_eq!(replies[0]["result"]["isError"], false);
    for rejected in &replies[2..] {
        assert_eq!(rejected["error"]["code"], -32602);
    }
    let read = json!({"name":"read_inbox","arguments":{}});
    let received = bridge_calls(&h, "quote", std::slice::from_ref(&read));
    let data = |v: &V| {
        serde_json::from_str::<V>(v["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
    };
    let inbox = data(&received[0]);
    assert_eq!(inbox["messages"].as_array().unwrap().len(), 1);
    assert_eq!(inbox["messages"][0]["text"], "compare totals");
    let ack = json!({"name":"ack_message","arguments":{"message":inbox["messages"][0]["id"],"key":"again"}});
    let replies = bridge_calls(&h, "quote", &[ack.clone(), ack, read]);
    assert_eq!(replies[0]["result"], replies[1]["result"]);
    assert_eq!(data(&replies[2])["messages"], json!([]));
    ok(h.path(), "plan freeze cart f1");
    ok(h.path(), "plan freeze quote f2");
}

#[test]
fn raw_run_credential_cannot_read_host_snapshot_and_is_single_use() {
    let h = Home::new();
    for args in [
        "plan shipping p",
        "plan approve shipping-v1 1 a",
        "plan dispatch d1",
    ] {
        ok(h.path(), args);
    }
    let mut host = h.peer();
    let grant=host.request(json!({"v":1,"id":"g","key":"issue","project":"p1","method":"plan.action","params":{"action":"grant","task":"cart","reader":true}}));
    let mut hello = h.hello();
    hello["params"]["credential"] = grant["result"]["credential"].clone();
    let mut run = h.raw();
    assert_eq!(
        run.request(hello.clone())["result"]["capabilities"],
        json!(["tool.call", "reader"])
    );
    assert_eq!(h.raw().request(hello)["error"]["code"], "unauthorized");
    assert_eq!(
        run.call("tool.call", json!({"name":"quota","arguments":{"key":"x"}}))["error"]["code"],
        "unauthorized"
    );
    assert_eq!(
        run.call("project.snapshot", json!({}))["error"]["code"],
        "unauthorized"
    );
    ok(h.path(), "plan freeze cart f");
}

#[test]
fn coordination_crash_recovers_the_old_writer_without_dispatching_again() {
    let mut h = Home::new();
    for args in [
        "plan shipping p",
        "plan approve shipping-v1 1 a",
        "plan dispatch d1",
    ] {
        ok(h.path(), args);
    }
    h.crash();
    h.start();
    let state = ok(h.path(), "plan status check");
    assert_eq!(state["view"]["tasks"][0]["state"], "interrupted");
    assert_eq!(state["view"]["attempts"], 1);
    assert!(!cli(h.path(), "plan dispatch d2").status.success());
    assert_eq!(
        fs::read_dir(h.path().join("planning-trees"))
            .unwrap()
            .count(),
        1
    );
}

#[test]
fn paired_memory_review_reaches_a_real_bridge_and_a_redacted_markdown_preview() {
    let h = Home::new();
    ok(h.path(), "plan shipping draft");
    ok(h.path(), "plan approve shipping-v1 1 approve");
    let mut child = cmd(h.path(), Path::new(CLI))
        .args(["plan", "suggest", "cart", "new_rule"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(include_bytes!("../../fixtures/plans/shipping-rule.json"))
        .unwrap();
    assert!(child.wait_with_output().unwrap().status.success());
    let pending = ok(h.path(), "plan review 0 read");
    assert_eq!(pending["revisions"][0]["status"], "proposed");
    ok(h.path(), "plan decide shipping.threshold 1 approve accept");
    ok(h.path(), "plan dispatch first");
    let brief = ok(h.path(), "plan briefing cart 1 inspect");
    let initial = &brief["briefing"];
    let data = |v: &V| {
        serde_json::from_str::<V>(v["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
    };
    let calls = bridge_calls(
        &h,
        "cart",
        &[
            json!({"name":"read_briefing","arguments":{"page":1}}),
            json!({"name":"search_memory","arguments":{"query":"COUPONS"}}),
            json!({"name":"decide","arguments":{"name":"shipping.threshold","revision":1,"verdict":"forget","key":"fake"}}),
            json!({"name":"ack_briefing","arguments":{"page":1,"digest":initial["digest"],"key":"read"}}),
            json!({"name":"report_result","arguments":{"summary":"see /Users/private/dev","evidence":["case7"],"key":"report"}}),
            json!({"name":"quota","arguments":{"key":"limit"}}),
        ],
    );
    assert_eq!(data(&calls[0])["briefing"], *initial);
    assert!(
        data(&calls[1])["facts"][0]
            .as_str()
            .unwrap()
            .contains("shipping.threshold r1")
    );
    assert_eq!(calls[2]["error"]["code"], -32602);
    for c in &calls[3..] {
        assert_eq!(c["result"]["isError"], false, "{c}");
    }
    ok(h.path(), "plan freeze cart preserve");
    let preview = cli(h.path(), "plan handoff cart review");
    assert!(preview.status.success());
    let packet = String::from_utf8(preview.stdout).unwrap();
    for item in [
        "Task cart",
        "shipping.threshold r1",
        "quota",
        "[redacted]",
        "cart-unit pending",
        "case7",
        "branchraft plan status",
    ] {
        assert!(packet.contains(item), "{packet}");
    }
    assert!(!packet.contains("private/dev"));
    let retention = ok(h.path(), "plan purge_preview inventory");
    assert_eq!(retention["revisions"], 1);
    assert_eq!(retention["retained_snapshots"], json!([initial["run"]]));
    assert_eq!(retention["worktrees"], json!([initial["run"]]));
    assert_eq!(
        ok(h.path(), "plan review 0 again")["revisions"][0]["status"],
        "approved"
    );
    assert_eq!(ok(h.path(), "plan status after")["view"]["attempts"], 1);
}

#[test]
fn paired_owner_can_preview_dispatch_and_reconcile_synthetic_costs() {
    let h = Home::new();
    let run = |s: &str| ok(h.path(), s);
    run("plan shipping propose");
    run("plan approve shipping-v1 1 approve");
    let balanced = run("plan route cart r");
    assert_eq!(balanced["decision"]["selected"], "B");
    assert_eq!(balanced["decision"]["ranked"][0]["scores"]["total"], 765000);
    let quality = run("plan route cart quality q");
    assert_eq!(quality["decision"]["selected"], "A");
    assert_eq!(quality["decision"]["ranked"][0]["scores"]["total"], 825000);
    run("plan configure cart balanced U 10000 cap");
    run("plan configure quote balanced - 0 zero");
    let blocked = cli(h.path(), "plan dispatch one");
    assert!(!blocked.status.success());
    assert_eq!(run("plan status status")["view"]["attempts"], 0);
    run("plan configure cart quality pick");
    run("plan dispatch one");
    let before = run("plan costs costs");
    let report = &before["report"];
    assert_eq!(report["totals"]["spend"]["missing"], 1);
    assert!(report["totals"]["spend"]["actual"].is_null());
    let id = report["attempts"][0]["run"].as_str().unwrap();
    assert_eq!(run(&format!("plan receipt {id} read")), quality);
    let row = json!({"source":"invoice","reference":"a1","run":id,"currency":"USD","amountMicros":"42","corrects":null});
    for k in ["first", "retry"] {
        let mut c = cmd(h.path(), Path::new(CLI))
            .args(["plan", "charge", k])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        c.stdin
            .take()
            .unwrap()
            .write_all(row.to_string().as_bytes())
            .unwrap();
        assert!(c.wait_with_output().unwrap().status.success());
    }
    let after = run("plan costs 0 4294967295 check");
    assert_eq!(after["report"]["charges"].as_array().unwrap().len(), 1);
    assert_eq!(after["report"]["totals"]["spend"]["actual"]["micros"], "42");
    assert_eq!(after["report"]["totals"]["accepted"], 0);
    assert!(
        run("plan costs 1 2 old")["report"]["attempts"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}
