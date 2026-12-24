//! In-memory, single-connection, synthetic protocol peer. There is no subprocess
//! execution, real credential exchange, socket access, or durable admission.
use crate::*;
use branchraft_domain::*;
use std::collections::HashMap;

#[derive(Default)]
pub struct Stub {
    authenticated: bool,
    cursor: Sequence,
    task: Option<TaskView>,
    run: Option<RunView>,
    history: HashMap<MutationKey, (Mutation, ResultBody)>,
}

#[derive(Clone, PartialEq, Eq)]
enum Mutation {
    Queue(Submit),
    Start(Launch),
}

fn error(id: RequestId, code: Failure, current_revision: Option<Revision>) -> Frame {
    Frame::Error(ErrorReply {
        v: V1,
        id,
        error: ErrorInfo {
            code,
            message: format!("Fixture request refused ({code:?})"),
            retryable: false,
            current_revision,
        },
    })
}
fn success(id: RequestId, result: ResultBody) -> Frame {
    Frame::Success(Success { v: V1, id, result })
}

impl Stub {
    /// One fixture principal in one project with exactly one approved task.
    pub fn handle(&mut self, request: Request) -> Vec<Frame> {
        let (id, project, op) = match request {
            Request::Hello { id, params, .. } => {
                self.authenticated = false;
                if !params.versions.contains(&1) {
                    return vec![error(id, Failure::VersionMismatch, None)];
                }
                if params.credential != "fixture-only" {
                    return vec![error(id, Failure::Unauthorized, None)];
                }
                self.authenticated = true;
                return vec![success(
                    id,
                    ResultBody::Negotiated(Negotiated {
                        version: V1,
                        capabilities: vec![
                            "project.snapshot".into(),
                            "task.submit".into(),
                            "run.start".into(),
                        ],
                    }),
                )];
            }
            Request::Snapshot { id, project, .. } => (id, project, None),
            Request::Submit {
                id,
                project,
                key,
                params,
                ..
            } => (id, project, Some((key, Mutation::Queue(params)))),
            Request::Launch {
                id,
                project,
                key,
                params,
                ..
            } => (id, project, Some((key, Mutation::Start(params)))),
            other => return vec![error(other.id().clone(), Failure::InvalidParams, None)],
        };
        if !self.authenticated || project.as_str() != "p1" {
            return vec![error(id, Failure::Unauthorized, None)];
        }
        let Some((key, mutation)) = op else {
            return vec![success(
                id,
                ResultBody::Snapshot(Snapshot {
                    project,
                    cursor: self.cursor,
                    tasks: self.task.iter().cloned().collect(),
                    runs: self.run.iter().cloned().collect(),
                    candidates: vec![],
                }),
            )];
        };
        if let Some((prior, reply)) = self.history.get(&key) {
            return vec![if prior == &mutation {
                success(id, reply.clone())
            } else {
                error(id, Failure::KeyConflict, None)
            }];
        }
        let seq = self.cursor.next().expect("fixture admits two operations");
        let (result, event) = match &mutation {
            Mutation::Queue(p) => {
                if p.plan.as_str() != "pl1" || p.task.as_str() != "t1" {
                    return vec![error(id, Failure::InvalidParams, None)];
                }
                let initial = Revision::new(3).unwrap();
                if p.revision != initial || self.task.is_some() {
                    return vec![error(
                        id,
                        Failure::StaleRevision,
                        Some(self.task.as_ref().map_or(initial, |t| t.revision)),
                    )];
                }
                let data = TaskView {
                    task: p.task.clone(),
                    state: TaskState::Queued,
                    revision: initial.next().unwrap(),
                };
                self.task = Some(data.clone());
                (
                    ResultBody::Task(data.clone()),
                    Event::Task {
                        v: V1,
                        project,
                        seq,
                        data,
                    },
                )
            }
            Mutation::Start(p) => {
                let Some(task) = self.task.as_mut() else {
                    return vec![error(id, Failure::InvalidParams, None)];
                };
                if p.task != task.task || p.agent.as_str() != "a1" {
                    return vec![error(id, Failure::InvalidParams, None)];
                }
                if task.revision != p.revision
                    || !task
                        .state
                        .permits(Authority::Scheduler, TaskState::Assigned)
                {
                    return vec![error(id, Failure::StaleRevision, Some(task.revision))];
                }
                task.revision = task.revision.next().unwrap();
                task.state = TaskState::Assigned;
                let data = RunView {
                    run: "run1".to_owned().try_into().unwrap(),
                    agent: p.agent.clone(),
                    task: p.task.clone(),
                    generation: Generation::FIRST,
                    state: RunState::Preparing,
                };
                self.run = Some(data.clone());
                (
                    ResultBody::Run(data.clone()),
                    Event::Run {
                        v: V1,
                        project,
                        seq,
                        data: Assignment {
                            task: task.clone(),
                            run: data,
                        },
                    },
                )
            }
        };
        self.history.insert(key, (mutation, result.clone()));
        self.cursor = seq;
        vec![success(id, result), Frame::Event(event)]
    }
}
