//! Serialized coordination for a single local Git fixture. An active writer
//! has no subprocess. Only the daemon owner may consume the handle to freeze it.
mod delivery;
mod graph;
mod memory;
mod peer;
pub use graph::validate;
pub use peer::{Grant, Tickets};

use branchraft_domain::{Authority, MutationKey, RunId, RunState, TaskId, TaskState, Work};
use branchraft_git::{Admission, Assignment, Repository, Writer};
use branchraft_store::{Actor, Change, Commit, Control, Error, Progress, Result, Schedule, Store};
use branchraft_wire::{Coordination as Reply, PlanAction, QueueRow, QueueView, local};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, path::Path};

pub struct Coordinator {
    store: Store,
    repo: Repository,
    writers: HashMap<TaskId, Writer>,
    tickets: Tickets,
    epochs: HashMap<RunId, u64>,
    next_expiry: std::time::Instant,
}

fn token(s: &str) -> String {
    local::hex(&Sha256::digest(s.as_bytes()))[..48].to_owned()
}

fn changed(receipt: String) -> Reply {
    Reply::Changed { receipt }
}

fn work<'a>(s: &'a Schedule, id: &TaskId) -> Result<&'a Work> {
    s.plan
        .tasks
        .iter()
        .chain(s.children.iter().filter_map(|(w, ok)| ok.then_some(w)))
        .find(|w| &w.id == id)
        .ok_or(Error::Missing)
}
fn run<'a>(s: &'a Schedule, id: &TaskId) -> Result<&'a Progress> {
    s.runs
        .iter()
        .rev()
        .find(|r| &r.job.task == id)
        .ok_or(Error::Missing)
}

fn failure(e: branchraft_git::Error) -> Error {
    use branchraft_git::Error as G;
    match e {
        G::Store(e) => e,
        G::Scope | G::Invalid | G::Unsupported => Error::Invalid,
        _ => Error::Recovery,
    }
}

impl Coordinator {
    pub fn open(store: Store, home: &Path, tickets: Tickets) -> Result<Self> {
        let repo = Repository::fixture(store.clone(), home).map_err(failure)?;
        store.expire(repo.project())?;
        store.initialize_memory(repo.project())?;
        for item in repo.inventory().map_err(failure)? {
            if item.phase == branchraft_store::Phase::Sealing {
                // No ref write on restart. An absent publication stays held.
                let _ = repo.reconcile(&item.job.run);
            }
        }
        let coordinator = Self {
            store,
            repo,
            writers: HashMap::new(),
            tickets,
            epochs: HashMap::new(),
            next_expiry: std::time::Instant::now() + std::time::Duration::from_secs(3600),
        };
        coordinator.recover_delivery()?;
        Ok(coordinator)
    }
    pub fn busy(&self) -> bool {
        !self.writers.is_empty()
    }
    fn schedule(&self) -> Result<Schedule> {
        self.store.schedule(self.repo.project())
    }
    fn apply(
        &self,
        principal: &str,
        authority: Authority,
        key: &MutationKey,
        action: Control,
    ) -> Result<Reply> {
        let c = self.store.apply(
            self.repo.project(),
            &Actor {
                principal: principal.into(),
                authority,
            },
            key,
            Change::Plan(action),
        )?;
        let receipt = match c {
            Commit::Applied(r) | Commit::Replayed(r) => r,
        };
        Ok(changed(receipt.seq.get().to_string()))
    }

    /// Fencing revokes grants but never assumes that a lost worker has exited.
    pub fn tick(&mut self) -> Result<()> {
        self.store.expire_memory(self.repo.project())?;
        if std::time::Instant::now() >= self.next_expiry {
            self.store.expire(self.repo.project())?;
            self.next_expiry = std::time::Instant::now() + std::time::Duration::from_secs(3600);
        }
        if !self.busy() {
            return Ok(());
        }
        let s = self.schedule()?;
        for r in &s.runs {
            if r.job.state == RunState::Running && (r.missed || s.expired) {
                let reason = if s.expired { "wall_limit" } else { "suspect" };
                let key = format!("f_{}", token(r.job.run.as_str()))
                    .try_into()
                    .map_err(|_| Error::Invalid)?;
                self.apply(
                    "clock",
                    Authority::Scheduler,
                    &key,
                    Control::Fence {
                        run: r.job.run.clone(),
                        generation: r.job.generation,
                        reason: reason.into(),
                    },
                )?;
            }
        }
        Ok(())
    }

    pub fn host(&mut self, key: &MutationKey, request: PlanAction) -> Result<Reply> {
        self.tick()?;
        use PlanAction::*;
        let action = match request {
            Delivery { command } => return self.delivery(key, command),
            Route { task, preference } => {
                return Ok(Reply::Route {
                    decision: Box::new(self.store.route_preview(
                        self.repo.project(),
                        task,
                        preference.map(|v| *v),
                    )?),
                });
            }
            Configure { task, preference } => Control::Configure { task, preference },
            RouteReceipt { run } => {
                return Ok(Reply::Route {
                    decision: Box::new(self.store.route_receipt(self.repo.project(), run)?),
                });
            }
            Costs { period } => {
                return Ok(Reply::Costs {
                    report: Box::new(self.store.cost_report(self.repo.project(), period)?),
                });
            }
            Charge { charge } => Control::Charge(charge),
            PurgePreview => return self.purge_preview(),
            Suggest { task, draft } => Control::Suggest { task, draft },
            Decide {
                name,
                revision,
                verdict,
            } => Control::Decide {
                name,
                revision,
                verdict,
            },
            ReviewMemory { offset } => {
                return Ok(Reply::Review {
                    revisions: self.store.review_memory(self.repo.project(), offset)?,
                });
            }
            Briefing { task, page } => {
                return self.page(&run(&self.schedule()?, &task)?.job.run, page);
            }
            Handoff { task } => return self.handoff(&task),
            Shipping => Control::Propose(validate(graph::shipping())?),
            Propose { plan } => Control::Propose(validate(plan)?),
            Approve { plan, revision } => Control::Approve(plan, revision),
            ApproveChild { task } => Control::ApproveChild(task),
            Status => return self.view(),
            Dispatch => return self.dispatch(key),
            Pause => Control::Pause(true),
            Resume => Control::Pause(false),
            Cancel { task } => Control::Cancel(task),
            Freeze { task } => {
                let state = self.schedule()?;
                let r = run(&state, &task)?;
                if let Some(writer) = self.writers.remove(&task) {
                    return Ok(changed(writer.freeze().map_err(failure)?.oid));
                }
                return Ok(changed(
                    self.repo.reconcile(&r.job.run).map_err(failure)?.oid,
                ));
            }
            Grant { task, reader } => return self.grant(&task, reader),
            Revoke { task } => {
                let state = self.schedule()?;
                let r = run(&state, &task)?;
                *self.epochs.entry(r.job.run.clone()).or_default() += 1;
                return Ok(changed("revoked".into()));
            }
        };
        self.apply("owner", Authority::Human, key, action)
    }

    fn dependencies(s: &Schedule, task: &Work) -> Option<Vec<RunId>> {
        task.needs
            .iter()
            .map(|id| {
                let dep = run(s, id).ok()?;
                (dep.job.state == RunState::Frozen && dep.reason.is_none() && !dep.context_pending)
                    .then(|| dep.job.run.clone())
            })
            .collect()
    }

    fn dispatch(&mut self, key: &MutationKey) -> Result<Reply> {
        let s = self.schedule()?;
        let run_id: RunId = format!("r_{}", token(key.as_str()))
            .try_into()
            .map_err(|_| Error::Invalid)?;
        if let Some(r) = s.runs.iter().find(|r| r.job.run == run_id) {
            return Ok(changed(r.job.task.as_str().to_owned()));
        }
        if !s.approved || s.paused {
            return Err(Error::Denied);
        }
        if s.expired || s.runs.len() >= s.plan.limits.max_attempts as usize {
            return Err(Error::Limit);
        }
        let mut blocked = Error::ScopeBusy;
        for row in s.tasks.iter().filter(|t| t.state == TaskState::Queued) {
            let task = work(&s, &row.id)?;
            let Some(dependencies) = Self::dependencies(&s, task) else {
                continue;
            };
            let a = Assignment {
                key: key.clone(),
                task: row.id.clone(),
                expected: row.revision,
                agent: task.agent.clone(),
                run: run_id.clone(),
                scopes: task.writes.clone(),
            };
            match self.repo.admit_after(a, &dependencies).map_err(failure) {
                Err(Error::ScopeBusy | Error::Busy) => continue,
                Err(e @ (Error::RouteHeld | Error::Unavailable)) => {
                    blocked = e;
                    continue;
                }
                Err(e) => return Err(e),
                Ok(Admission::Fresh(writer)) => {
                    self.writers.insert(row.id.clone(), writer);
                }
                Ok(Admission::Replayed(_)) => {}
            }
            return Ok(changed(row.id.as_str().to_owned()));
        }
        Err(blocked)
    }

    fn view(&self) -> Result<Reply> {
        let s = self.schedule()?;
        let mut tasks = vec![];
        for row in &s.tasks {
            let spec = work(&s, &row.id)?;
            let r = run(&s, &row.id).ok();
            let mut reason = r.and_then(|r| {
                r.reason
                    .clone()
                    .or_else(|| r.context_pending.then(|| "briefing_required".into()))
            });
            if row.state == TaskState::Queued {
                reason = if s.expired || s.runs.len() >= s.plan.limits.max_attempts as usize {
                    Some("limit_reached".into())
                } else if s.paused {
                    Some("paused".into())
                } else if Self::dependencies(&s, spec).is_none() {
                    let dep = spec
                        .needs
                        .iter()
                        .find(|d| {
                            run(&s, d).ok().is_none_or(|r| {
                                r.job.state != RunState::Frozen
                                    || r.reason.is_some()
                                    || r.context_pending
                            })
                        })
                        .ok_or(Error::Integrity)?;
                    let holder = work(&s, dep)?;
                    let path = spec.writes.iter().find(|raw| {
                        branchraft_domain::Scope::parse(raw).is_some_and(|scope| {
                            holder
                                .writes
                                .iter()
                                .filter_map(|w| branchraft_domain::Scope::parse(w))
                                .any(|s| s.conflicts(&scope))
                        })
                    });
                    Some(match path {
                        Some(p) => format!(
                            "scope_busy {p} held by {} until its snapshot is ready",
                            dep.as_str()
                        ),
                        None => format!("awaiting_dependency_base {}", dep.as_str()),
                    })
                } else {
                    s.runs
                        .iter()
                        .find(|r| r.job.agent == spec.agent && !r.job.released)
                        .map(|holder| format!("agent_busy {}", holder.job.task.as_str()))
                };
                if reason.is_none()
                    && self
                        .store
                        .route_preview(self.repo.project(), row.id.clone(), None)?
                        .selected
                        .is_none()
                {
                    reason = Some("route_held".into());
                }
            }
            let state = match r {
                Some(r) if row.state == TaskState::Assigned => format!("{:?}", r.job.state),
                _ => format!("{:?}", row.state),
            }
            .to_ascii_lowercase();
            tasks.push(QueueRow {
                task: row.id.clone(),
                agent: spec.agent.clone(),
                state,
                reason,
                base: r.map(|r| r.base.clone()),
                frozen: r.and_then(|r| r.frozen.clone()),
            });
        }
        Ok(Reply::Queue {
            view: Box::new(QueueView {
                plan: s.plan,
                approved: s.approved,
                paused: s.paused || s.expired,
                attempts: s.runs.len() as u16,
                tasks,
                proposals: s.children.into_iter().map(|(w, _)| w).collect(),
                reports: s.reports,
            }),
        })
    }
}
