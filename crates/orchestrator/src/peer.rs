use super::*;
use branchraft_domain::{Generation, ProjectId};
use branchraft_store::{Artifact, Peer};
use branchraft_wire::{Letter, Tool};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Clone)]
pub struct Grant {
    project: ProjectId,
    run: RunId,
    generation: Generation,
    epoch: u64,
    expires: Instant,
    reader: bool,
}

impl Grant {
    pub fn is_reader(&self) -> bool {
        self.reader
    }
}

/// A short-lived, single-use ticket is exchanged for a connection identity.
/// Restart loses all tickets. Never put a human credential in a bridge.
#[derive(Clone, Default)]
pub struct Tickets(Arc<Mutex<HashMap<String, Grant>>>);

impl Tickets {
    pub fn take(&self, secret: &str) -> Option<Grant> {
        self.0
            .lock()
            .ok()?
            .remove(secret)
            .filter(|g| g.expires > Instant::now())
    }
}

impl Coordinator {
    pub(super) fn grant(&self, task: &TaskId, reader: bool) -> Result<Reply> {
        let s = self.schedule()?;
        let r = run(&s, task)?;
        if r.job.state != RunState::Running || r.missed || s.expired {
            return Err(Error::Denied);
        }
        let mut tickets = self.tickets.0.lock().map_err(|_| Error::Closed)?;
        tickets.retain(|_, g| g.expires > Instant::now());
        if tickets.len() >= 64 {
            return Err(Error::Limit);
        }
        let credential = local::random_id()?;
        tickets.insert(
            credential.clone(),
            Grant {
                project: self.repo.project().clone(),
                run: r.job.run.clone(),
                generation: r.job.generation,
                reader,
                epoch: *self.epochs.get(&r.job.run).unwrap_or(&0),
                expires: Instant::now() + Duration::from_secs(300),
            },
        );
        Ok(Reply::Grant { credential })
    }

    pub fn tool(&mut self, g: &Grant, tool: Tool) -> Result<Reply> {
        if g.expires <= Instant::now()
            || g.project != *self.repo.project()
            || g.reader && !tool.reader()
            || self.epochs.get(&g.run).copied().unwrap_or_default() != g.epoch
        {
            return Err(Error::Denied);
        }
        self.tick()?;
        let s = self.schedule()?;
        let r = s
            .runs
            .iter()
            .find(|r| {
                r.job.run == g.run
                    && r.job.generation == g.generation
                    && r.job.state == RunState::Running
                    && !r.missed
                    && !s.expired
            })
            .ok_or(Error::Denied)?;
        let id = |key: &MutationKey| {
            format!(
                "m_{}",
                token(&format!("{}/{}", g.run.as_str(), key.as_str()))
            )
        };
        let (key, action) = match tool {
            Tool::ListTeammates {} => {
                return Ok(Reply::Team {
                    members: s
                        .runs
                        .iter()
                        .filter(|t| t.job.state == RunState::Running && t.job.run != g.run)
                        .map(|t| t.job.agent.as_str().to_owned())
                        .collect(),
                });
            }
            Tool::Heartbeat {} => {
                self.store.heartbeat(&g.project, &g.run, g.generation)?;
                return Ok(changed(
                    if r.context_pending {
                        "briefing_required"
                    } else {
                        "alive"
                    }
                    .into(),
                ));
            }
            Tool::ReadInbox {} => {
                let mut messages = vec![];
                for letter in self.store.inbox(&g.project, &g.run, g.generation)? {
                    let text = String::from_utf8(self.store.artifact(&g.project, &letter.body)?)
                        .map_err(|_| Error::Integrity)?;
                    messages.push(Letter {
                        id: letter.id,
                        sender: letter.sender,
                        text,
                    });
                }
                self.store.delivered(
                    &g.project,
                    &g.run,
                    g.generation,
                    messages.iter().map(|m| m.id.clone()).collect(),
                )?;
                return Ok(Reply::Inbox { messages });
            }
            Tool::SendMessage {
                recipient,
                key,
                text,
            } => {
                graph::text(&text, 8192)?;
                if !s.runs.iter().any(|m| {
                    m.job.agent == recipient
                        && m.job.run != g.run
                        && m.job.state == RunState::Running
                        && !m.missed
                }) {
                    return Err(Error::Denied);
                }
                let artifact = id(&key);
                let digest = token(&text);
                let bytes = text.into_bytes();
                let meta = Artifact {
                    id: artifact.clone(),
                    owner: g.run.as_str().into(),
                    protected: false,
                };
                match self.store.put_artifact(&g.project, meta, bytes.clone()) {
                    Ok(()) => {}
                    Err(Error::KeyConflict)
                        if self.store.artifact(&g.project, &artifact)? == bytes => {}
                    Err(e) => return Err(e),
                }
                (
                    key.clone(),
                    Peer::Send {
                        recipient,
                        artifact,
                        client: key,
                        digest,
                    },
                )
            }
            Tool::AckMessage { message, key } => {
                graph::text(&message, 64)?;
                (key, Peer::Ack(message))
            }
            Tool::RequestTask { task, key } => {
                let child = graph::child(task, work(&s, &r.job.task)?)?;
                (key, Peer::Child(child))
            }
            Tool::ReadBriefing { page } => return self.page(&g.run, page),
            Tool::AckBriefing { page, digest, key } => {
                if digest.len() != 64 || !digest.bytes().all(|c| c.is_ascii_hexdigit()) {
                    return Err(Error::Invalid);
                }
                (key, Peer::Acknowledge { page, digest })
            }
            Tool::SearchMemory { query } => {
                graph::text(&query, 128)?;
                let facts = self
                    .store
                    .scoped_search(&g.project, &g.run, &query)?
                    .into_iter()
                    .map(|d| format!("{} r{} {}", d.draft.name, d.revision.get(), d.draft.content))
                    .collect();
                return Ok(Reply::Memory { facts });
            }
            Tool::ProposeMemory { content, key } => {
                graph::text(&content, 2048)?;
                (
                    key.clone(),
                    Peer::Memory {
                        fact: id(&key)[..34].to_owned(),
                        content,
                    },
                )
            }
            Tool::ReportResult {
                summary,
                evidence,
                key,
            } => {
                graph::text(&summary, 512)?;
                if evidence.len() > 8
                    || evidence
                        .iter()
                        .any(|e| TaskId::try_from(e.clone()).is_err())
                {
                    return Err(Error::Invalid);
                }
                (key, Peer::Result { summary, evidence })
            }
            Tool::Quota { key } => (key, Peer::Quota),
        };
        self.apply(
            g.run.as_str(),
            Authority::Agent,
            &key,
            Control::Peer {
                run: g.run.clone(),
                generation: g.generation,
                action,
            },
        )
    }
}
