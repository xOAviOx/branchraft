//! Local fixture daemon. One process lock, one serialized command owner,
//! bounded independent client workers. No listener on an IP interface.
mod engine;
mod terminal;
use branchraft_orchestrator::{Coordinator, Grant, Tickets};

use crate::engine::{Engine, Reply, error, project, storage};
use branchraft_domain::{Failure, RequestId, Sequence};
use branchraft_store::Store;
use branchraft_wire::{
    self as w, Frame, Request, ResultBody,
    local::{self, Pairing},
};
use nix::poll::{PollFd, PollFlags, poll};
use std::{
    fs::{self, File},
    io::{self, BufReader, Write},
    os::{
        fd::AsFd,
        unix::{
            fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
            net::{UnixListener, UnixStream},
        },
    },
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{self, SyncSender},
    },
    thread,
    time::{Duration, Instant},
};

struct Socket {
    listener: UnixListener,
    path: PathBuf,
    identity: (u64, u64),
    _lock: File,
}

fn identity(path: &Path) -> io::Result<(u64, u64)> {
    let m = local::socket(path)?;
    Ok((m.dev(), m.ino()))
}

impl Socket {
    fn bind(home: &Path) -> io::Result<Option<Self>> {
        let path = home.join("br.sock");
        let lock_path = home.join("daemon.lock");
        let mut lock = File::options()
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(nix::fcntl::OFlag::O_NOFOLLOW.bits())
            .open(&lock_path)?;
        if !local::private(&lock_path)?.is_file() {
            return Err(local::invalid());
        }
        match lock.try_lock() {
            Ok(()) => {}
            Err(fs::TryLockError::WouldBlock) => return Ok(None),
            Err(fs::TryLockError::Error(e)) => return Err(e),
        }
        // Refuse unknown objects, even if a probe fails. Only reclaim the
        // exact private socket recorded by a prior process in this home.
        match identity(&path) {
            Ok((dev, ino)) => {
                if fs::read_to_string(&lock_path)? != format!("{dev} {ino}")
                    || !matches!(UnixStream::connect(&path),Err(e) if e.kind()==io::ErrorKind::ConnectionRefused)
                    || identity(&path)? != (dev, ino)
                {
                    return Err(local::invalid());
                }
                fs::remove_file(&path)?;
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        // Set the final socket permissions at creation, before concurrent clients probe it.
        // Still single threaded here, before opening SQLite or starting any workers.
        let saved = nix::sys::stat::umask(nix::sys::stat::Mode::from_bits_truncate(0o177));
        let listener = UnixListener::bind(&path);
        nix::sys::stat::umask(saved);
        let listener = listener?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
        let identity = identity(&path)?;
        lock.set_len(0)?;
        write!(lock, "{} {}", identity.0, identity.1)?;
        lock.sync_all()?;
        listener.set_nonblocking(true)?;
        Ok(Some(Self {
            listener,
            path,
            identity,
            _lock: lock,
        }))
    }
}

impl Drop for Socket {
    fn drop(&mut self) {
        if identity(&self.path).ok() == Some(self.identity) {
            let _ = fs::remove_file(&self.path);
        }
    }
}

fn reply(socket: &mut UnixStream, id: RequestId, result: Reply) -> io::Result<()> {
    let v = w::V1;
    let frame = match result {
        Ok(result) => Frame::Success(w::Success { v, id, result }),
        Err(error) => Frame::Error(w::ErrorReply { v, id, error }),
    };
    local::send(socket, &frame)
}

fn authenticate(
    io: &mut BufReader<UnixStream>,
    pair: &Pairing,
    tickets: &Tickets,
) -> io::Result<Option<Grant>> {
    local::verify_peer(io.get_ref())?;
    let Frame::Request(req) = local::receive(io)? else {
        return Err(local::invalid());
    };
    let id = req.id().clone();
    let failure = match req {
        Request::Hello { params, .. } if pair.accepts(&params.credential) => {
            if params.versions.contains(&1) {
                return reply(
                    io.get_mut(),
                    id,
                    Ok(ResultBody::Negotiated(w::Negotiated {
                        version: w::V1,
                        capabilities: [
                            "fixture",
                            "plan.action",
                            "project.open",
                            "project.snapshot",
                            "project.watch",
                            "agent.create",
                            "agent.rename",
                            "agent.pin",
                            "agent.list",
                            "task.submit",
                            "run.start",
                            "run.stop",
                            "run.output",
                            "run.usage",
                            "term.attach",
                            "term.focus",
                            "term.blur",
                            "term.resize",
                            "term.input",
                            "term.poll",
                            "term.detach",
                            "doctor",
                            "daemon.shutdown",
                        ]
                        .into_iter()
                        .filter(|method| !pair.editor || *method != "plan.action")
                        .map(str::to_owned)
                        .collect(),
                    })),
                )
                .map(|_| None);
            }
            Failure::VersionMismatch
        }
        Request::Hello { params, .. } if params.versions.contains(&1) => {
            if let Some(grant) = tickets.take(&params.credential) {
                let mode = if grant.is_reader() {
                    "reader"
                } else {
                    "writer"
                };
                reply(
                    io.get_mut(),
                    id,
                    Ok(ResultBody::Negotiated(w::Negotiated {
                        version: w::V1,
                        capabilities: vec!["tool.call".into(), mode.into()],
                    })),
                )?;
                return Ok(Some(grant));
            }
            Failure::Unauthorized
        }
        _ => Failure::Unauthorized,
    };
    reply(io.get_mut(), id, Err(error(failure)))?;
    Err(local::invalid())
}

fn watch(
    socket: &mut UnixStream,
    store: &Store,
    id: RequestId,
    mut after: Sequence,
) -> io::Result<()> {
    let mut first = true;
    loop {
        let page = match store.replay(&project(), after, 256) {
            Ok(p) if p.head.get() - after.get() <= 256 => p,
            Ok(_) => return reply(socket, id, Err(error(Failure::ResyncRequired))),
            Err(e) => return reply(socket, id, Err(storage(e))),
        };
        if first {
            reply(
                socket,
                id.clone(),
                Ok(ResultBody::Watching(w::Watching { watching: after })),
            )?;
            first = false;
        }
        if !page.events.is_empty() {
            let snapshot = store.snapshot(&project()).map_err(|_| local::invalid())?;
            for record in page.events {
                let seq = record.seq;
                let Some(event) = engine::event(record, &snapshot.jobs) else {
                    return reply(socket, id, Err(error(Failure::ResyncRequired)));
                };
                local::send(socket, &Frame::Event(event))?;
                after = seq;
            }
        }
        // Dedicated watch connections have no further incoming frames.
        let mut fds = [PollFd::new(socket.as_fd(), PollFlags::POLLIN)];
        if poll(&mut fds, 40u16)? != 0 {
            return Ok(());
        }
    }
}

enum Answer {
    Body(Reply),
    Attached(branchraft_runtime::Viewer),
}

struct Call {
    grant: Option<Grant>,
    request: Request,
    answer: SyncSender<Answer>,
}

fn serve(
    socket: UnixStream,
    pair: &Pairing,
    store: &Store,
    queue: SyncSender<Call>,
    tickets: Tickets,
) -> io::Result<()> {
    socket.set_read_timeout(Some(Duration::from_secs(5)))?;
    socket.set_write_timeout(Some(Duration::from_secs(3)))?;
    let mut io = BufReader::new(socket);
    let grant = authenticate(&mut io, pair, &tickets)?;
    io.get_ref()
        .set_read_timeout(Some(Duration::from_secs(65)))?;
    let mut console = None;
    loop {
        let Frame::Request(req) = local::receive(&mut io)? else {
            return Err(local::invalid());
        };
        let id = req.id().clone();
        if req.project() != Some(&project())
            || matches!(&req, Request::Tool { .. }) != grant.is_some()
        {
            return reply(io.get_mut(), id, Err(error(Failure::Unauthorized)));
        }
        let result = match req {
            Request::Watch { params, .. } if console.is_none() && io.buffer().is_empty() => {
                return watch(io.get_mut(), store, id, params.after);
            }
            Request::Focus { .. }
            | Request::Blur { .. }
            | Request::Detach { .. }
            | Request::Resize { .. }
            | Request::Input { .. }
            | Request::Poll { .. } => terminal::Console::handle(&mut console, req),
            Request::Attach { .. } if console.is_some() => Err(error(Failure::ScopeBusy)),
            _ => {
                let (answer, rx) = mpsc::sync_channel(1);
                if queue
                    .try_send(Call {
                        grant: grant.clone(),
                        request: req,
                        answer,
                    })
                    .is_err()
                {
                    return reply(io.get_mut(), id, Err(error(Failure::ScopeBusy)));
                }
                match rx
                    .recv_timeout(Duration::from_secs(10))
                    .map_err(|_| local::invalid())?
                {
                    Answer::Body(result) => result,
                    Answer::Attached(view) => match terminal::Console::attach(view) {
                        Ok(mut c) => {
                            let frame = c.poll();
                            console = Some(c);
                            frame
                        }
                        Err(e) => Err(e),
                    },
                }
            }
        };
        let shutdown = matches!(result, Ok(ResultBody::Shutdown(_)));
        reply(io.get_mut(), id, result)?;
        if shutdown {
            return Ok(());
        }
    }
}

fn run() -> io::Result<()> {
    nix::sys::stat::umask(nix::sys::stat::Mode::from_bits_truncate(0o077));
    let home = local::home(false)?;
    let pair = Arc::new(Pairing::load(&home)?);
    if local::fingerprint(&std::env::current_exe()?)? != pair.daemon {
        return Err(local::invalid());
    }
    let Some(socket) = Socket::bind(&home)? else {
        return Ok(());
    };
    let mut owner = Engine::open(&home, &pair)?;
    let (queue, rx) = mpsc::sync_channel::<Call>(32);
    let mut clients: Vec<thread::JoinHandle<()>> = vec![];
    let mut idle = Instant::now();
    let tickets = Tickets::default();
    let mut plans: Option<Coordinator> = None;
    let mut next_tick = Instant::now();
    let mut shutdown = None;
    loop {
        clients.retain(|t| !t.is_finished());
        if let Some(deadline) = shutdown {
            if clients.is_empty() || Instant::now() >= deadline {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(10));
            continue;
        }
        if clients.is_empty() && !owner.busy() && !plans.as_ref().is_some_and(Coordinator::busy) {
            if idle.elapsed() >= Duration::from_secs(60) {
                return Ok(());
            }
        } else {
            idle = Instant::now()
        }
        for _ in 0..8 {
            match socket.listener.accept() {
                Ok((stream, _)) if clients.len() < 24 => {
                    stream.set_nonblocking(false)?;
                    let (token, store, tx) = (pair.clone(), owner.store.clone(), queue.clone());
                    let credentials = tickets.clone();
                    clients.push(thread::spawn(move || {
                        let _ = serve(stream, &token, &store, tx, credentials);
                    }));
                }
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
        owner.tick();
        if Instant::now() >= next_tick {
            if let Some(c) = plans.as_mut() {
                let _ = c.tick();
            }
            next_tick = Instant::now() + Duration::from_secs(1);
        }
        if let Ok(call) = rx.recv_timeout(Duration::from_millis(10)) {
            let answer = match call.request {
                Request::Plan { key, params, .. } if !pair.editor => {
                    let response = (|| {
                        if plans.is_none() {
                            plans = Some(Coordinator::open(
                                owner.store.clone(),
                                &home,
                                tickets.clone(),
                            )?);
                        }
                        plans
                            .as_mut()
                            .ok_or(branchraft_store::Error::Closed)?
                            .host(&key, *params)
                    })();
                    Answer::Body(response.map(ResultBody::Coordination).map_err(storage))
                }
                Request::Tool { params, .. } => {
                    let response = match (plans.as_mut(), call.grant) {
                        (Some(c), Some(g)) => c.tool(&g, *params),
                        _ => Err(branchraft_store::Error::Denied),
                    };
                    Answer::Body(response.map(ResultBody::Coordination).map_err(storage))
                }
                Request::Shutdown { .. } if plans.as_ref().is_some_and(Coordinator::busy) => {
                    Answer::Body(Err(error(Failure::ScopeBusy)))
                }
                Request::Attach { params, .. } => match owner.attach(params) {
                    Ok(view) => Answer::Attached(view),
                    Err(e) => Answer::Body(Err(e)),
                },
                request => Answer::Body(owner.handle(request)),
            };
            if matches!(answer, Answer::Body(Ok(ResultBody::Shutdown(_)))) {
                shutdown = Some(Instant::now() + Duration::from_millis(300));
            }
            let _ = call.answer.send(answer);
        }
    }
}

fn main() -> std::process::ExitCode {
    if run().is_err() {
        eprintln!(
            "Branchraft could not start or maintain its private fixture service. Check pairing, ownership and schema."
        );
        std::process::ExitCode::FAILURE
    } else {
        std::process::ExitCode::SUCCESS
    }
}
