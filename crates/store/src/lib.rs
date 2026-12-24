//! Daemon-only storage. Clone the handle, never the connection. No SQL or
//! user-supplied callbacks cross this boundary.
mod artifacts;
pub use artifacts::{Artifact, Retention};
mod database;
pub mod fixture;
mod journal;
mod read;
mod usage;
pub use usage::ObservedUsage;

pub use journal::delivery::{DeliveryInput, DeliveryInputs, Promotion, Verified};
pub use journal::memory::HandoffEvidence;
pub use journal::plans::{Control, Mail, Peer, Progress, Schedule};
pub use journal::trees::{DependencyBase, Ownership, Phase, Reservation, TreeStep};
pub use journal::{Actor, Change, Commit, Event, Project, Receipt};
pub use read::{Agent, Decision, Job, Page, Snapshot, Task};

use branchraft_domain::Revision;
use database::Database;
use std::{
    io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{self, SyncSender, TrySendError},
    },
    thread::{self, JoinHandle},
};

pub const SCHEMA_VERSION: u16 = database::MIGRATIONS.len() as u16;

pub type Result<T> = std::result::Result<T, Error>;

/// Keep low-level details out of client messages. The daemon maps these to wire codes.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("private storage unavailable")]
    Io(#[from] io::Error),
    #[error("database operation failed")]
    Sql(#[from] rusqlite::Error),
    #[error("invalid stored record")]
    Encoding(#[from] serde_json::Error),
    #[error("storage requires a private owner-only location")]
    Permissions,
    #[error("another writer owns this store")]
    Locked,
    #[error("storage queue full")]
    Busy,
    #[error("storage worker stopped")]
    Closed,
    #[error("incompatible schema version {0}")]
    Version(i64),
    #[error("integrity or migration history mismatch")]
    Integrity,
    #[error("insufficient backup space")]
    Space,
    #[error("invalid parameters")]
    Invalid,
    #[error("unknown record")]
    Missing,
    #[error("idempotency key already used")]
    KeyConflict,
    #[error("stale revision")]
    Stale(Revision),
    #[error("operation not permitted")]
    Denied,
    #[error("project requires recovery")]
    Recovery,
    #[error("refresh snapshot before replay")]
    Resync,
    #[error("limit reached")]
    Limit,
    #[error("scope is held by another run")]
    ScopeBusy,
    #[error("no eligible route under the current policy")]
    RouteHeld,
    #[error("no eligible profile available")]
    Unavailable,
}

type Request = Box<dyn FnOnce(&mut Database) + Send>;

struct Worker {
    requests: Option<SyncSender<Request>>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.requests.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[derive(Clone)]
pub struct Store(Arc<Worker>);

impl Store {
    /// Open a dedicated local directory, migrate if needed and quarantine
    /// interrupted writers before admitting any requests.
    pub fn open(home: impl AsRef<Path>) -> Result<Self> {
        Self::start(Database::open(home.as_ref(), None)?)
    }

    /// Restore a verified SQLite backup into an entirely new directory.
    /// Cache files are not included. Existing stores are never replaced.
    pub fn restore(backup: impl AsRef<Path>, fresh_home: impl AsRef<Path>) -> Result<Self> {
        Self::start(Database::open(fresh_home.as_ref(), Some(backup.as_ref()))?)
    }

    /// Make a verified, self-contained database file in this store's private home.
    pub fn backup(&self) -> Result<PathBuf> {
        self.call(|db| db.backup())
    }

    fn start(mut db: Database) -> Result<Self> {
        journal::recover(&mut db.conn)?;
        artifacts::reconcile(&mut db)?;
        let (tx, rx) = mpsc::sync_channel::<Request>(64);
        let thread = thread::Builder::new()
            .name("branchraft-store".into())
            .spawn(move || {
                for request in rx {
                    request(&mut db);
                }
            })?;
        Ok(Self(Arc::new(Worker {
            requests: Some(tx),
            thread: Some(thread),
        })))
    }

    fn call<T: Send + 'static>(
        &self,
        f: impl FnOnce(&mut Database) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let (tx, rx) = mpsc::sync_channel(1);
        self.0
            .requests
            .as_ref()
            .ok_or(Error::Closed)?
            .try_send(Box::new(move |db| {
                let _ = tx.send(f(db));
            }))
            .map_err(|e| match e {
                TrySendError::Full(_) => Error::Busy,
                TrySendError::Disconnected(_) => Error::Closed,
            })?;
        rx.recv().map_err(|_| Error::Closed)?
    }
}

#[cfg(test)]
mod tests;
