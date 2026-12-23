//! One serialized owner for p1. No SQL transaction spans a process operation.
use branchraft_domain::{
    Authority, Failure, MutationKey, ProjectId, RequestId, RunId, RunState, Sequence,
};
use branchraft_providers::fixture::Fixture;
use branchraft_runtime::{self as rt, Outcome};
use branchraft_store::{self as db, Change, Commit, Store};
use branchraft_wire::{self as w, Request, ResultBody as Body, local};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, FileExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

pub type Reply = Result<Body, w::ErrorInfo>;

pub fn error(code: Failure) -> w::ErrorInfo {
    w::ErrorInfo {
        message: match code {
            Failure::VersionMismatch => {
                "Update the local client and daemon together to support protocol v1."
            }
            Failure::Unauthorized => "Access denied.",
            Failure::Interrupted => "A prior writer still requires reconciliation.",
            Failure::ResyncRequired => "Refresh the project snapshot.",
            _ => "The fixture request could not be completed.",
        }
        .to_owned(),
        retryable: matches!(
            code,
            Failure::ScopeBusy | Failure::Timeout | Failure::ResyncRequired
        ),
        code,
        current_revision: None,
    }
}

pub fn storage(err: db::Error) -> w::ErrorInfo {
    use db::Error::*;
    error(match err {
        Stale(r) => {
            return w::ErrorInfo {
                current_revision: Some(r),
                ..error(Failure::StaleRevision)
            };
        }
        KeyConflict => Failure::KeyConflict,
        Invalid | Missing => Failure::InvalidParams,
        Denied => Failure::Unauthorized,
        ScopeBusy | Busy => Failure::ScopeBusy,
        Recovery => Failure::Interrupted,
        Limit => Failure::LimitReached,
        RouteHeld => Failure::BudgetUnknown,
        Unavailable => Failure::ProviderUnavailable,
        Resync => Failure::ResyncRequired,
        _ => Failure::Internal,
    })
}

pub fn project() -> ProjectId {
    "p1".to_owned().try_into().expect("fixture project")
}
pub fn number(n: u64) -> Sequence {
    n.to_string().try_into().expect("bounded sequence")
}
pub fn token() -> io::Result<RequestId> {
    local::random_id()?.try_into().map_err(|_| local::invalid())
}

fn agent(a: db::Agent) -> w::AgentView {
    w::AgentView {
        agent: a.id,
        name: a.name,
        pinned: a.pinned,
        revision: a.revision,
    }
}

fn snapshot(s: db::Snapshot) -> w::ProjectState {
    w::ProjectState {
        project: project(),
        cursor: s.cursor,
        needs_recovery: s.needs_recovery,
        agents: s.agents.into_iter().map(agent).collect(),
        tasks: s
            .tasks
            .into_iter()
            .map(|t| w::TaskView {
                task: t.id,
                revision: t.revision,
                state: t.state,
            })
            .collect(),
        runs: s
            .jobs
            .into_iter()
            .map(|j| w::LiveRun {
                agent: j.agent,
                run: j.run,
                task: j.task,
                generation: j.generation,
                revision: j.revision,
                state: j.state,
                released: j.released,
                mode: if j.interactive {
                    w::Mode::Interactive
                } else {
                    w::Mode::Managed
                },
            })
            .collect(),
    }
}

pub fn event(receipt: db::Receipt, jobs: &[db::Job]) -> Option<w::Event> {
    let project = project();
    let db::Receipt {
        seq,
        revision,
        event,
    } = receipt;
    let v = w::V1;
    Some(match event {
        db::Event::Agent {
            agent,
            name,
            pinned,
        } => w::Event::Agent {
            v,
            project,
            seq,
            data: w::AgentView {
                agent,
                name,
                pinned,
                revision,
            },
        },
        db::Event::Task { task, state } => w::Event::Task {
            v,
            project,
            seq,
            data: w::TaskView {
                task,
                state,
                revision,
            },
        },
        db::Event::Run {
            run,
            generation,
            state,
            task,
            task_revision,
            task_state,
            ..
        } => {
            let agent = jobs.iter().find(|j| j.run == run)?.agent.clone();
            w::Event::Run {
                v,
                project,
                seq,
                data: w::Assignment {
                    task: w::TaskView {
                        task: task.clone(),
                        state: task_state,
                        revision: task_revision,
                    },
                    run: w::RunView {
                        run,
                        generation,
                        state,
                        task,
                        agent,
                    },
                },
            }
        }
        _ => return None,
    })
}

// A copied lock has a different inode. The nonce also covers inode reuse.
fn writer_identity(file: &File) -> io::Result<[u8; 32]> {
    let metadata = file.metadata()?;
    let mut nonce = [0_u8; 64];
    if !metadata.is_file() || metadata.nlink() != 1 || metadata.len() != nonce.len() as u64 {
        return Err(local::invalid());
    }
    file.read_exact_at(&mut nonce, 0)?;
    Ok(Sha256::new()
        .chain_update(metadata.dev().to_le_bytes())
        .chain_update(metadata.ino().to_le_bytes())
        .chain_update(nonce)
        .finalize()
        .into())
}

// This is an allowlist of structured facts. Raw output and IDs stay private.
fn facts(session: &rt::Session) -> Vec<String> {
    use rt::Event::*;
    session
        .events()
        .into_iter()
        .map(|event| match event {
            Started => "Fixture started".into(),
            ProviderSession { .. } => "Session identified".into(),
            Activity => "Working".into(),
            Message => "Message received".into(),
            Waiting(reason) => format!("Waiting for {reason:?}"),
            Usage(u) => match u.reading.tokens {
                Some(t) => format!(
                    "Fixture tokens · {} input · {} cached · {} output",
                    t.input, t.cached, t.output
                ),
                None => "Token usage unknown".into(),
            },
            Result(true) => "Fixture reported success".into(),
            Result(false) | Failure => "Fixture reported failure".into(),
        })
        .collect()
}

pub struct Engine {
    pub store: Store,
    pub instance: RequestId,
    runtime: rt::Runtime,
    active: Vec<rt::Key>,
    uncertain: Vec<rt::Key>,
    scratch: PathBuf,
    fixture: PathBuf,
    digest: String,
    next_recovery: Instant,
    next_expiry: Instant,
    unhealthy: bool,
}

impl Engine {
    pub fn open(home: &Path, pair: &local::Pairing) -> io::Result<Self> {
        let scratch = home.join("scratch");
        local::directory(&scratch, true)?;
        let store = Store::open(home.join("state")).map_err(|_| local::invalid())?;
        store
            .register(db::Project {
                id: project(),
                common_dir: "fixture/p1".into(),
                device: "local".into(),
                baseline_oid: "0".repeat(40),
                integration_ref: "refs/branchraft/fixture".into(),
            })
            .map_err(|_| local::invalid())?;
        let uncertain = store
            .snapshot(&project())
            .map_err(|_| local::invalid())?
            .jobs
            .into_iter()
            .filter(|j| j.state == RunState::Interrupted && !j.released)
            .map(|j| rt::Key {
                project: project(),
                run: j.run,
                generation: j.generation,
            })
            .collect();
        let mut owner = Self {
            store,
            instance: token()?,
            runtime: rt::Runtime::default(),
            active: Vec::new(),
            uncertain,
            scratch,
            fixture: std::env::current_exe()?.with_file_name("branchraft-fixture-cli"),
            digest: pair.fixture.clone(),
            next_recovery: Instant::now(),
            next_expiry: Instant::now(),
            unhealthy: false,
        };
        owner.tick();
        Ok(owner)
    }

    pub fn busy(&self) -> bool {
        !self.active.is_empty() || !self.uncertain.is_empty()
    }

    fn apply(
        &self,
        authority: Authority,
        key: &MutationKey,
        change: Change,
    ) -> Result<(db::Receipt, bool), w::ErrorInfo> {
        let actor = db::Actor {
            principal: if authority == Authority::Runtime {
                "runtime"
            } else {
                "host"
            }
            .into(),
            authority,
        };
        match self
            .store
            .apply(&project(), &actor, key, change)
            .map_err(storage)?
        {
            Commit::Applied(r) => Ok((r, true)),
            Commit::Replayed(r) => Ok((r, false)),
        }
    }

    fn internal(&self, k: &rt::Key, phase: &str, change: Change) -> Result<(), w::ErrorInfo> {
        let key = format!("{phase}_{}", k.run.as_str())
            .try_into()
            .map_err(|_| error(Failure::Internal))?;
        self.apply(Authority::Runtime, &key, change).map(|_| ())
    }

    /// An old fixture holds the lock for its entire working lifetime. A
    /// delayed start must acquire it and check the revocation marker first.
    fn reconcile(&self, k: &rt::Key) -> io::Result<()> {
        let id = k.run.as_str();
        if id.len() != 49 || !id.starts_with('r') || !id[1..].bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err(local::invalid());
        }
        let expected = self
            .store
            .fixture_guard(&k.project, &k.run)
            .map_err(|_| local::invalid())?
            .ok_or_else(local::invalid)?;
        if expected == [0; 32] {
            // No spawn can occur before the durable arm transaction.
            return self.confirm(k, b"unarmed", expected);
        }
        local::directory(&self.scratch, false)?;
        let dir = self.scratch.join(id);
        local::directory(&dir, false)?;
        let path = dir.join("writer.lock");
        if !local::private(&path)?.is_file() {
            return Err(local::invalid());
        }
        let file = File::options()
            .read(true)
            .write(true)
            .custom_flags(nix::fcntl::OFlag::O_NOFOLLOW.bits())
            .open(path)?;
        file.try_lock().map_err(|_| local::invalid())?;
        if writer_identity(&file)? != expected {
            return Err(local::invalid());
        }
        let marker = dir.join("revoked");
        match File::options()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&marker)
        {
            Ok(f) => f.sync_all()?,
            Err(e)
                if e.kind() == io::ErrorKind::AlreadyExists
                    && local::private(&marker)?.is_file() => {}
            Err(e) => return Err(e),
        }
        File::open(dir)?.sync_all()?;
        self.confirm(k, b"revoked", expected)
    }

    fn confirm(&self, k: &rt::Key, reason: &[u8], guard: [u8; 32]) -> io::Result<()> {
        self.internal(
            k,
            "recover",
            Change::ConfirmStopped {
                run: k.run.clone(),
                generation: k.generation,
                proof: Sha256::new()
                    .chain_update(reason)
                    .chain_update(guard)
                    .chain_update(k.run.as_str())
                    .chain_update(k.generation.get().to_le_bytes())
                    .finalize()
                    .into(),
            },
        )
        .map_err(|_| local::invalid())
    }

    pub fn tick(&mut self) {
        if Instant::now() >= self.next_expiry {
            self.next_expiry = Instant::now() + Duration::from_secs(3600);
            if self.store.expire(&project()).is_err() {
                self.unhealthy = true;
            }
        }
        if !self.uncertain.is_empty() && Instant::now() >= self.next_recovery {
            self.next_recovery = Instant::now() + Duration::from_millis(250);
            for key in std::mem::take(&mut self.uncertain) {
                if self.reconcile(&key).is_err() {
                    self.uncertain.push(key)
                }
            }
        }
        for k in std::mem::take(&mut self.active) {
            let Some(exit) = self.runtime.get(&k).and_then(|s| s.wait(Duration::ZERO)) else {
                self.active.push(k);
                continue;
            };
            // Persist the last observed prefix even on failure or interruption.
            // No charge is created and receipt retries are safe.
            if let Some(session) = self.runtime.get(&k) {
                let samples = session.usage();
                if !samples.is_empty()
                    && self
                        .store
                        .ingest_usage(&k.project, &k.run, k.generation, samples)
                        .is_err()
                {
                    self.unhealthy = true;
                    self.active.push(k);
                    continue;
                }
            }
            let success = matches!(exit.outcome, Outcome::Reported | Outcome::InteractiveExit);
            let proof = Sha256::digest(format!(
                "closed/{}/{}/{:?}/{:?}/{}",
                k.run.as_str(),
                k.generation.get(),
                exit.code,
                exit.outcome,
                exit.elapsed.as_nanos()
            ))
            .into();
            if !exit.group_closed {
                if self
                    .internal(
                        &k,
                        "interrupt",
                        Change::InterruptFixture {
                            run: k.run.clone(),
                            generation: k.generation,
                        },
                    )
                    .is_err()
                    || self.runtime.quarantine(&k).is_err()
                {
                    self.active.push(k);
                    self.unhealthy = true;
                } else {
                    self.uncertain.push(k);
                }
                continue;
            }
            if self
                .internal(
                    &k,
                    "finish",
                    Change::FinishFixture {
                        run: k.run.clone(),
                        generation: k.generation,
                        success,
                        output: self.runtime.get(&k).map(facts).unwrap_or_default(),
                        proof,
                    },
                )
                .is_err()
                || self.runtime.retire(&k).is_err()
            {
                self.unhealthy = true;
                self.active.push(k);
            }
        }
    }

    fn adapter(&self) -> io::Result<Fixture> {
        if local::fingerprint(&self.fixture)? != self.digest {
            return Err(local::invalid());
        }
        Fixture::guarded(&self.fixture).map_err(|_| local::invalid())
    }

    fn dispatch(
        &mut self,
        k: rt::Key,
        mode: w::Mode,
        adapter: Fixture,
    ) -> Result<(), w::ErrorInfo> {
        let dir = self.scratch.join(k.run.as_str());
        let mode = match mode {
            w::Mode::Managed => rt::Mode::Managed,
            w::Mode::Interactive => rt::Mode::Interactive(rt::Size { cols: 80, rows: 24 }),
        };
        let setup = || -> io::Result<()> {
            local::directory(&self.scratch, false)?;
            fs::DirBuilder::new().mode(0o700).create(&dir)?;
            let mut file = File::options()
                .read(true)
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(dir.join("writer.lock"))?;
            file.write_all(local::random_id()?.as_bytes())?;
            file.sync_all()?;
            File::open(&dir)?.sync_all()?;
            File::open(&self.scratch)?.sync_all()?;
            self.internal(
                &k,
                "arm",
                Change::ArmFixture {
                    run: k.run.clone(),
                    generation: k.generation,
                    guard: writer_identity(&file)?,
                },
            )
            .map_err(|_| local::invalid())
        };
        if setup().is_err() || self.runtime.spawn(k.clone(), &dir, &adapter, mode).is_err() {
            return self.internal(
                &k,
                "failed",
                Change::FinishFixture {
                    run: k.run.clone(),
                    generation: k.generation,
                    output: Vec::new(),
                    success: false,
                    proof: Sha256::digest(format!("not-started/{}", k.run.as_str())).into(),
                },
            );
        }
        self.active.push(k.clone());
        if let Err(e) = self.internal(
            &k,
            "started",
            Change::Started {
                run: k.run.clone(),
                generation: k.generation,
            },
        ) {
            if let Some(session) = self.runtime.get(&k) {
                session.interrupt()
            }
            self.unhealthy = true;
            return Err(e);
        }
        Ok(())
    }

    pub fn attach(&self, target: w::Target) -> Result<rt::Viewer, w::ErrorInfo> {
        let key = rt::Key {
            project: project(),
            run: target.run,
            generation: target.generation,
        };
        self.runtime
            .get(&key)
            .and_then(|s| s.attach().ok())
            .ok_or_else(|| error(Failure::InvalidParams))
    }

    pub fn handle(&mut self, request: Request) -> Reply {
        use w::Request::*;
        let invalid = || error(Failure::InvalidParams);
        let snapshot_now = || self.store.snapshot(&project()).map_err(storage);
        let (role, key, change) = match request {
            Open { .. } | Snapshot { .. } => return Ok(Body::Project(snapshot(snapshot_now()?))),
            List { .. } => {
                return Ok(Body::Agents(w::AgentList {
                    agents: snapshot_now()?.agents.into_iter().map(agent).collect(),
                }));
            }
            Usage { params, .. } => {
                let saved = self
                    .store
                    .observed_usage(&project(), &params.run, params.generation)
                    .map_err(storage)?;
                let tokens = saved.allocation.tokens;
                let count = |n: u64| branchraft_domain::TokenCount::try_from(n.to_string()).ok();
                return Ok(Body::Measured(w::ObservedUsage {
                    run: params.run,
                    generation: params.generation,
                    records: saved.records,
                    source: saved.source.map(|s| s.label().into()),
                    incomplete: saved.incomplete,
                    input_tokens: tokens.and_then(|t| count(t.input)),
                    cached_input_tokens: tokens.and_then(|t| count(t.cached)),
                    cache_write_tokens: tokens.and_then(|t| count(t.cache_write)),
                    output_tokens: tokens.and_then(|t| count(t.output)),
                    reasoning_output_tokens: tokens.and_then(|t| t.reasoning).and_then(count),
                    estimate_usd_micros: saved
                        .allocation
                        .estimate_usd_micros
                        .and_then(|n| n.to_string().try_into().ok()),
                }));
            }
            Output { params, .. } => {
                let key = rt::Key {
                    project: project(),
                    run: params.run,
                    generation: params.generation,
                };
                let saved = self
                    .store
                    .fixture_output(&key.project, &key.run, key.generation)
                    .map_err(storage)?;
                let lines = self.runtime.get(&key).map(facts).unwrap_or(saved);
                return Ok(Body::Output(w::ManagedOutput { lines }));
            }
            Doctor { .. } => {
                let space =
                    rustix::fs::statvfs(&self.scratch).map_err(|_| error(Failure::Internal))?;
                return Ok(Body::Doctor(w::Diagnostics {
                    instance: self.instance.clone(),
                    version: env!("CARGO_PKG_VERSION").into(),
                    arch: std::env::consts::ARCH.into(),
                    schema: db::SCHEMA_VERSION,
                    free_bytes: number(space.f_bavail.saturating_mul(space.f_frsize)),
                    fixture_available: self.adapter().is_ok(),
                    project_trusted: true,
                    needs_recovery: self.unhealthy || snapshot_now()?.needs_recovery,
                    active: self.active.len() as u16,
                    live_providers: false,
                }));
            }
            Shutdown { .. } if !self.busy() => {
                return Ok(Body::Shutdown(w::Shutdown { shutdown: true }));
            }
            Shutdown { .. } => return Err(error(Failure::ScopeBusy)),
            Create { key, params, .. } => (
                Authority::Human,
                key,
                Change::CreateAgent {
                    agent: params.agent,
                    name: params.name,
                },
            ),
            Rename { key, params, .. } => (
                Authority::Human,
                key,
                Change::RenameAgent {
                    agent: params.agent,
                    name: params.name,
                    expected: params.revision,
                },
            ),
            Pin { key, params, .. } => (
                Authority::Human,
                key,
                Change::PinAgent {
                    agent: params.agent,
                    pinned: params.pinned,
                    expected: params.revision,
                },
            ),
            Submit { key, params, .. }
                if params.plan.as_str() == "fixture"
                    && params.revision == branchraft_domain::Revision::FIRST =>
            {
                (
                    Authority::Human,
                    key,
                    Change::QueueFixture { task: params.task },
                )
            }
            Launch { key, params, .. } => {
                if self.unhealthy {
                    return Err(error(Failure::Interrupted));
                }
                let run: RunId = format!(
                    "r{}",
                    &local::hex(&Sha256::digest(key.as_str().as_bytes()))[..48]
                )
                .try_into()
                .map_err(|_| invalid())?;
                let (receipt, fresh) = self.apply(
                    Authority::Scheduler,
                    &key,
                    Change::LaunchFixture {
                        task: params.task.clone(),
                        expected: params.revision,
                        agent: params.agent.clone(),
                        run: run.clone(),
                        interactive: params.mode == w::Mode::Interactive,
                    },
                )?;
                let db::Event::Run {
                    generation, state, ..
                } = receipt.event
                else {
                    return Err(error(Failure::Internal));
                };
                if fresh {
                    let k = rt::Key {
                        project: project(),
                        run: run.clone(),
                        generation,
                    };
                    match self.adapter() {
                        Ok(adapter) => self.dispatch(k, params.mode, adapter)?,
                        Err(_) => self.internal(
                            &k,
                            "failed",
                            Change::FinishFixture {
                                run: run.clone(),
                                generation,
                                output: Vec::new(),
                                success: false,
                                proof: Sha256::digest(format!(
                                    "profile-unavailable/{}",
                                    run.as_str()
                                ))
                                .into(),
                            },
                        )?,
                    }
                }
                return Ok(Body::Run(w::RunView {
                    run,
                    generation,
                    state,
                    task: params.task,
                    agent: params.agent,
                }));
            }
            Stop { key, params, .. } => {
                let k = rt::Key {
                    project: project(),
                    run: params.run.clone(),
                    generation: params.generation,
                };
                let (r, fresh) = self.apply(
                    Authority::Human,
                    &key,
                    Change::StopFixture {
                        run: params.run,
                        generation: params.generation,
                    },
                )?;
                if fresh {
                    self.runtime
                        .get(&k)
                        .ok_or_else(|| error(Failure::Interrupted))?
                        .interrupt()
                }
                let Some(w::Event::Run { data, .. }) = event(r, &snapshot_now()?.jobs) else {
                    return Err(invalid());
                };
                return Ok(Body::Run(data.run));
            }
            _ => return Err(invalid()),
        };
        let (r, _) = self.apply(role, &key, change)?;
        match event(r, &[]) {
            Some(w::Event::Task { data, .. }) => Ok(Body::Task(data)),
            Some(w::Event::Agent { data, .. }) => Ok(Body::Agent(data)),
            _ => Err(invalid()),
        }
    }
}
