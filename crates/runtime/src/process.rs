use crate::{
    Error, Exit, Key, Launch, Mode, Outcome, Result, Session, Shared, State, display, stream,
};
use nix::{
    errno::Errno,
    fcntl::{FcntlArg, OFlag, fcntl},
    sys::signal::{Signal, killpg},
    unistd::{Pid, getpgid},
};
use portable_pty::{Child, CommandBuilder, ExitStatus, native_pty_system};
use rustix::process::{WaitIdOptions, waitid};
use std::{
    io::{self, Read, Write},
    os::{
        fd::{AsRawFd, RawFd},
        unix::process::CommandExt,
    },
    path::PathBuf,
    process::{Command, Stdio},
    sync::{Arc, Condvar, Mutex, OnceLock},
    thread,
    time::{Duration, Instant},
};

const GRACE: Duration = Duration::from_secs(5);
const TICK: Duration = Duration::from_millis(10);

type Handle = Box<dyn Child + Send + Sync>;

/// Only this owner can signal or reap. Both launch paths create a new group
/// whose leader is the direct child. Never load a PID from user input or disk.
struct Group {
    child: Handle,
    id: Pid,
    reaped: bool,
}

impl Group {
    fn own(mut child: Handle) -> Result<Self> {
        let Some(pid) = child.process_id().filter(|p| *p > 1) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::Process);
        };
        let id = Pid::from_raw(pid as i32);
        if getpgid(Some(id)) != Ok(id) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::Process);
        }
        Ok(Self {
            child,
            id,
            reaped: false,
        })
    }

    // WNOWAIT keeps the leader's PID reserved until the last group signal.
    fn exited(&mut self) -> Result<bool> {
        let pid = rustix::process::Pid::from_raw(self.id.as_raw()).ok_or(Error::Process)?;
        match waitid(
            rustix::process::WaitId::Pid(pid),
            WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT | WaitIdOptions::EXITED,
        ) {
            Ok(status) => Ok(status.is_some()),
            Err(rustix::io::Errno::INTR) => Ok(false),
            Err(rustix::io::Errno::CHILD) => {
                self.reaped = true;
                Err(Error::Process)
            }
            Err(_) => Err(Error::Process),
        }
    }

    fn signal(&self, signal: Signal) -> Result<()> {
        if self.reaped {
            return Err(Error::Closed);
        }
        match killpg(self.id, signal) {
            Ok(()) | Err(Errno::ESRCH) => Ok(()),
            Err(_) => Err(Error::Process),
        }
    }

    fn finish(&mut self) -> Result<(ExitStatus, bool)> {
        if self.reaped {
            return Err(Error::Closed);
        }
        // The leader has exited or exceeded its grace period. Ensure no
        // inherited writers survive it before draining the remaining output.
        // Darwin may return EPERM for a group containing only the zombie
        // leader. Reap it and check for surviving group members separately.
        if self.signal(Signal::SIGKILL).is_err() && !self.exited()? {
            return Err(Error::Process);
        }
        let status = self.child.wait().map_err(|_| Error::Process)?;
        self.reaped = true;
        for _ in 0..50 {
            // Signal zero only checks existence. Never signal a reaped PID.
            if killpg(self.id, None) == Err(Errno::ESRCH) {
                return Ok((status, true));
            }
            thread::sleep(TICK);
        }
        Ok((status, false))
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        if !self.reaped {
            let _ = self.signal(Signal::SIGKILL);
            let _ = self.child.wait();
        }
    }
}

fn nonblocking(fd: RawFd) -> Result<()> {
    let flags = fcntl(fd, FcntlArg::F_GETFL).map_err(|_| Error::Process)?;
    fcntl(
        fd,
        FcntlArg::F_SETFL(OFlag::from_bits_retain(flags) | OFlag::O_NONBLOCK),
    )
    .map_err(|_| Error::Process)?;
    Ok(())
}

// An inherited descriptor outside the owned group must not keep the owner
// blocked in read/join indefinitely. A timed-out drain withholds closure proof.
struct Drain<R> {
    source: R,
    deadline: Arc<OnceLock<Instant>>,
}
impl<R: Read> Read for Drain<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            if self
                .deadline
                .get()
                .is_some_and(|end| Instant::now() >= *end)
            {
                return Err(io::ErrorKind::TimedOut.into());
            }
            match self.source.read(buf) {
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(4))
                }
                result => return result,
            }
        }
    }
}

struct Spawned {
    stdin: Option<std::process::ChildStdin>,
    group: Group,
    stdout: Box<dyn Read + Send>,
    stderr: Option<std::process::ChildStderr>,
    display: Option<display::Display>,
}

fn spawn(plan: &Launch, dir: &std::path::Path, mode: Mode) -> Result<Spawned> {
    let env = [
        ("HOME", dir.as_os_str()),
        ("TERM", "xterm-256color".as_ref()),
        ("LANG", "en_US.UTF-8".as_ref()),
        ("SHELL", "/bin/sh".as_ref()),
    ];
    match mode {
        Mode::Managed => {
            let mut child = Command::new(&plan.executable)
                .args(&plan.args)
                .current_dir(dir)
                .env_clear()
                .envs(env)
                .stdin(if plan.stdin.is_some() {
                    Stdio::piped()
                } else {
                    Stdio::null()
                })
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .process_group(0)
                .spawn()
                .map_err(|_| Error::Process)?;
            let stdin = child.stdin.take();
            let stdout = Box::new(child.stdout.take().expect("piped output"));
            let stderr = child.stderr.take().expect("piped diagnostics");
            let group = Group::own(Box::new(child))?;
            nonblocking(stdout.as_raw_fd())?;
            nonblocking(stderr.as_raw_fd())?;
            if let Some(pipe) = &stdin {
                nonblocking(pipe.as_raw_fd())?;
            }
            Ok(Spawned {
                stdin,
                group,
                stdout,
                stderr: Some(stderr),
                display: None,
            })
        }
        Mode::Interactive(size) => {
            let pair = native_pty_system()
                .openpty(size.checked()?)
                .map_err(|_| Error::Process)?;
            let mut builder = CommandBuilder::new(&plan.executable);
            builder.env_clear();
            for (name, value) in env {
                builder.env(name, value)
            }
            builder.args(&plan.args);
            builder.cwd(dir);
            builder.umask(Some(0o077));
            // Duplicates share the master file description. Nonblocking
            // writes make lease transfer independent of a frozen child.
            let fd = pair.master.as_raw_fd().ok_or(Error::Process)?;
            nonblocking(fd)?;
            let stdout = pair.master.try_clone_reader().map_err(|_| Error::Process)?;
            let writer = pair.master.take_writer().map_err(|_| Error::Process)?;
            let child = pair
                .slave
                .spawn_command(builder)
                .map_err(|_| Error::Process)?;
            drop(pair.slave);
            Ok(Spawned {
                stdin: None,
                group: Group::own(child)?,
                stdout,
                stderr: None,
                display: Some(display::Display::new(size, pair.master, writer)),
            })
        }
    }
}

pub(super) fn launch(key: Key, dir: PathBuf, plan: Launch, mode: Mode) -> Result<Session> {
    let start = Instant::now();
    let Spawned {
        stdin,
        mut group,
        stdout,
        stderr,
        display,
    } = spawn(&plan, &dir, mode)?;
    let shared = Arc::new(Shared {
        key,
        state: Mutex::new(State {
            display,
            ..State::default()
        }),
        wake: Condvar::new(),
    });
    let session = shared.clone();
    let supervisor = thread::Builder::new()
        .name("branchraft-owner".into())
        .spawn(move || {
            let drain = Arc::new(OnceLock::new());
            let stdout = Drain {
                source: stdout,
                deadline: drain.clone(),
            };
            let stderr = stderr.map(|source| Drain {
                source,
                deadline: drain.clone(),
            });
            // Feed the prompt independently of output and cancellation. A
            // stalled child cannot retain the supervisor past the drain deadline.
            let input = stdin.zip(plan.stdin).map(|(mut pipe, bytes)| {
                let end = drain.clone();
                thread::spawn(move || -> io::Result<()> {
                    let mut rest = &bytes[..];
                    while !rest.is_empty() {
                        if end
                            .get()
                            .is_some_and(|deadline| Instant::now() >= *deadline)
                        {
                            return Err(io::ErrorKind::TimedOut.into());
                        }
                        match pipe.write(rest) {
                            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
                            Ok(n) => rest = &rest[n..],
                            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                            Err(e) if e.kind() == io::ErrorKind::WouldBlock => thread::sleep(TICK),
                            Err(e) => return Err(e),
                        }
                    }
                    Ok(())
                })
            });
            let reader = session.clone();
            let output = thread::spawn(move || match plan.parser {
                Some(parser) => stream::read(stdout, parser, &reader),
                None => display::read(stdout, &reader),
            });
            let diagnostics =
                stderr.map(|mut pipe| thread::spawn(move || io::copy(&mut pipe, &mut io::sink())));
            let mut deadline = None;
            let mut escalated = false;
            let mut failed = false;
            loop {
                match group.exited() {
                    Ok(true) => break,
                    Ok(false) => {}
                    Err(_) => {
                        failed = true;
                        break;
                    }
                }
                let state = session.lock();
                if state.stopping && deadline.is_none() {
                    if group.signal(Signal::SIGINT).is_err() {
                        failed = true;
                        break;
                    }
                    deadline = Some(Instant::now() + GRACE);
                }
                if deadline.is_some_and(|end| Instant::now() >= end) {
                    escalated = true;
                    break;
                }
                drop(session.wake.wait_timeout(state, TICK));
            }
            let result = group.finish();
            if result.is_err() {
                failed = true;
            }
            drop(group);
            let (status, closed) = match result {
                Ok((s, c)) => (Some(s), c),
                Err(_) => (None, false),
            };
            let _ = drain.set(Instant::now() + Duration::from_secs(1));
            if input.is_some_and(|t| !matches!(t.join(), Ok(Ok(())))) {
                failed = true;
            }
            if !matches!(output.join(), Ok(Ok(()))) {
                failed = true;
            }
            let stderr_bytes = match diagnostics.map(|t| t.join()) {
                Some(Ok(Ok(n))) => n,
                None => 0,
                _ => {
                    failed = true;
                    0
                }
            };
            let mut state = session.lock();
            if let Some(d) = state.display.as_mut() {
                d.close();
            }
            let outcome = if state.stopping {
                Outcome::Interrupted
            } else if failed || !closed {
                Outcome::Inconclusive
            } else if let Outcome::Held(reason) = state.stream.outcome() {
                Outcome::Held(reason)
            } else if !status.as_ref().is_some_and(ExitStatus::success) {
                Outcome::Failed
            } else if mode == Mode::Managed {
                state.stream.outcome()
            } else {
                Outcome::InteractiveExit
            };
            let signal = status.as_ref().and_then(|s| s.signal().map(str::to_owned));
            let code = status.filter(|_| signal.is_none()).map(|s| s.exit_code());
            state.exit = Some(Exit {
                key: session.key.clone(),
                outcome,
                code,
                signal,
                elapsed: start.elapsed(),
                escalated,
                group_closed: closed && !failed,
                stderr_bytes,
            });
            session.wake.notify_all();
        })
        .map_err(|_| Error::Process)?;
    Ok(Session {
        mode,
        shared,
        supervisor: Some(supervisor),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixStream;

    #[test]
    fn unfinished_output_cannot_hold_cleanup_open_forever() {
        let (read, _still_open) = UnixStream::pair().unwrap();
        nonblocking(read.as_raw_fd()).unwrap();
        let deadline = Arc::new(OnceLock::new());
        deadline
            .set(Instant::now() + Duration::from_millis(15))
            .unwrap();
        let mut drain = Drain {
            source: read,
            deadline,
        };
        assert_eq!(
            drain.read(&mut [0; 8]).unwrap_err().kind(),
            io::ErrorKind::TimedOut
        );
    }
}
