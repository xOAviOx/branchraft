//! Per-daemon session ownership. No provider names, IPC or storage.
mod display;
mod filter;
mod process;
mod stream;

use branchraft_domain::{Generation, ProjectId, RunId};
pub use display::{Frame, Lease, Screen, Size, Viewer};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, MutexGuard},
    thread::JoinHandle,
    time::Duration,
};
pub use stream::{Event, Hold, InvalidRecord, Outcome, Parser, Usage};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    #[error("invalid execution profile or working directory")]
    Profile,
    #[error("run already owned or session limit reached")]
    Busy,
    #[error("cannot start or control the child process")]
    Process,
    #[error("invalid terminal size or input")]
    Invalid,
    #[error("no live terminal")]
    Closed,
    #[error("foreground lease required")]
    Lease,
    #[error("unexpected input sequence")]
    Sequence,
    #[error("input buffer full")]
    Backpressure,
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    pub project: ProjectId,
    pub run: RunId,
    pub generation: Generation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Interactive(Size),
    Managed,
}

pub struct Capabilities {
    pub interactive: bool,
    pub managed: bool,
    pub resume: bool,
}

/// Only a trusted adapter may supply a program and fixed arguments. The host
/// verifies workspace trust and the executable before constructing the adapter.
pub struct Launch {
    pub executable: PathBuf,
    pub args: Vec<String>,
    /// Bounded managed input, never placed in arguments or the environment.
    pub stdin: Option<Vec<u8>>,
    pub parser: Option<Box<dyn Parser>>,
}

pub trait Adapter {
    fn authorize(&self, _key: &Key) -> Result<()> {
        Ok(())
    }
    fn probe(&self) -> Result<()>;
    fn capabilities(&self) -> Capabilities;
    fn prepare(&self, mode: Mode) -> Result<Launch>;
    fn resume_spec(&self) -> Option<Launch> {
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exit {
    pub key: Key,
    pub outcome: Outcome,
    pub code: Option<u32>,
    pub signal: Option<String>,
    pub elapsed: Duration,
    pub escalated: bool,
    pub group_closed: bool,
    /// Count only. No raw diagnostics or prompt content retained.
    pub stderr_bytes: u64,
}

#[derive(Default)]
struct State {
    display: Option<display::Display>,
    stream: stream::Summary,
    stopping: bool,
    exit: Option<Exit>,
}

struct Shared {
    key: Key,
    state: Mutex<State>,
    wake: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().expect("session state")
    }
}

/// Owned by the runtime. Closing the last viewer has no effect on its lifetime.
pub struct Session {
    mode: Mode,
    shared: Arc<Shared>,
    supervisor: Option<JoinHandle<()>>,
}

impl Session {
    pub fn attach(&self) -> Result<Viewer> {
        Viewer::attach(self.shared.clone())
    }

    pub fn events(&self) -> Vec<Event> {
        self.shared.lock().stream.events.clone()
    }

    pub fn usage(&self) -> Vec<Usage> {
        self.events()
            .into_iter()
            .filter_map(|event| match event {
                Event::Usage(u) => Some(u),
                _ => None,
            })
            .collect()
    }

    /// Request an interrupt once. The owner retains the group until it has
    /// closed or the five-second grace period requires escalation.
    pub fn interrupt(&self) {
        let mut state = self.shared.lock();
        if state.exit.is_none() {
            state.stopping = true;
            self.shared.wake.notify_all();
        }
    }

    pub fn wait(&self, timeout: Duration) -> Option<Exit> {
        let (state, _) = self
            .shared
            .wake
            .wait_timeout_while(self.shared.lock(), timeout, |s| s.exit.is_none())
            .expect("session state");
        state.exit.clone()
    }

    pub fn stop(&self) -> Result<Exit> {
        self.interrupt();
        self.wait(Duration::from_secs(8)).ok_or(Error::Process)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.interrupt();
        if let Some(handle) = self.supervisor.take() {
            let _ = handle.join();
        }
    }
}

#[derive(Default)]
pub struct Runtime {
    sessions: Vec<Session>,
}

impl Runtime {
    pub fn spawn(
        &mut self,
        key: Key,
        workdir: &Path,
        adapter: &dyn Adapter,
        mode: Mode,
    ) -> Result<&Session> {
        if mode == Mode::Managed
            && self
                .sessions
                .iter()
                .filter(|s| s.mode == Mode::Managed && s.shared.key.project == key.project)
                .count()
                >= 2
        {
            return Err(Error::Busy);
        }
        if self.sessions.len() >= 4
            || self
                .sessions
                .iter()
                .map(|s| &s.shared.key)
                .any(|k| k.project == key.project && k.run == key.run)
        {
            return Err(Error::Busy);
        }
        if !workdir.is_absolute() || !workdir.is_dir() || workdir.is_symlink() {
            return Err(Error::Profile);
        }
        let dir = workdir.canonicalize().map_err(|_| Error::Profile)?;
        adapter.authorize(&key)?;
        adapter.probe()?;
        let plan = adapter.prepare(mode)?;
        if !plan.executable.is_absolute()
            || !plan.executable.is_file()
            || plan.executable.is_symlink()
            || plan.executable.starts_with(&dir)
            || plan
                .stdin
                .as_ref()
                .is_some_and(|b| mode != Mode::Managed || b.len() > 64 * 1024)
            || plan.parser.is_some() != (mode == Mode::Managed)
        {
            return Err(Error::Profile);
        }
        self.sessions.push(process::launch(key, dir, plan, mode)?);
        Ok(self.sessions.last().expect("new session"))
    }

    pub fn get(&self, key: &Key) -> Option<&Session> {
        self.sessions.iter().find(|s| &s.shared.key == key)
    }

    /// Only after the owner has persisted an interrupted state and retained
    /// the writer claim. An unconfirmed exit cannot be retired as successful.
    pub fn quarantine(&mut self, key: &Key) -> Result<()> {
        let exit = self
            .get(key)
            .and_then(|s| s.wait(Duration::ZERO))
            .ok_or(Error::Busy)?;
        if exit.group_closed {
            return Err(Error::Process);
        }
        self.sessions.retain(|s| &s.shared.key != key);
        Ok(())
    }

    /// Call only after the daemon has accounted for this generation's exit.
    pub fn retire(&mut self, key: &Key) -> Result<Exit> {
        let exit = self
            .get(key)
            .ok_or(Error::Closed)?
            .wait(Duration::ZERO)
            .ok_or(Error::Busy)?;
        if !exit.group_closed {
            return Err(Error::Process);
        }
        self.sessions.retain(|s| &s.shared.key != key);
        Ok(exit)
    }
}
