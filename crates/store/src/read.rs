use crate::{Error, Receipt, Result, Store};
use branchraft_domain::{
    AgentId, Generation, ProjectId, Revision, RunId, RunState, Sequence, TaskId, TaskState,
};
use rusqlite::{Connection, Params, Row, params};

#[derive(Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub cursor: Sequence,
    pub agents: Vec<Agent>,
    pub tasks: Vec<Task>,
    pub jobs: Vec<Job>,
    pub decisions: Vec<Decision>,
    pub needs_recovery: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Agent {
    pub id: AgentId,
    pub name: String,
    pub pinned: bool,
    pub revision: Revision,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Task {
    pub id: TaskId,
    pub state: TaskState,
    pub revision: Revision,
    pub outcome: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Job {
    pub run: RunId,
    pub task: TaskId,
    pub agent: AgentId,
    pub generation: Generation,
    pub state: RunState,
    pub revision: Revision,
    pub released: bool,
    pub interactive: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Decision {
    pub fact: String,
    pub revision: Revision,
    pub scope: String,
    pub key: String,
    pub content: String,
    pub source: String,
    pub actor: String,
    pub policy_digest: [u8; 32],
}

#[derive(Debug, PartialEq, Eq)]
pub struct Page {
    /// May exceed the last returned event. Continue from that event's sequence.
    pub head: Sequence,
    pub events: Vec<Receipt>,
}

pub(super) fn sequence(raw: i64) -> Result<Sequence> {
    raw.to_string().try_into().map_err(|_| Error::Integrity)
}
pub(super) fn revision(raw: u32) -> Result<Revision> {
    Revision::new(raw).ok_or(Error::Integrity)
}

fn query<T>(
    conn: &Connection,
    sql: &str,
    args: impl Params,
    decode: fn(&Row<'_>) -> Result<T>,
) -> Result<Vec<T>> {
    let mut stmt = conn.prepare_cached(sql)?;
    let mut rows = stmt.query(args)?;
    let mut result = Vec::new();
    while let Some(row) = rows.next()? {
        result.push(decode(row)?)
    }
    Ok(result)
}

const TASKS: &str = "SELECT id,json_quote(state),revision,outcome FROM tasks WHERE project=?1";
const JOBS: &str = "SELECT r.id,r.task,r.agent,r.generation,json_quote(r.state),r.revision,
    NOT EXISTS(SELECT 1 FROM claims c WHERE c.project=r.project AND c.run=r.id AND c.release_evidence IS NULL), r.mode='interactive'
    FROM runs r WHERE r.project=?1";

fn decode_task(r: &Row<'_>) -> Result<Task> {
    Ok(Task {
        id: r
            .get::<_, String>(0)?
            .try_into()
            .map_err(|_| Error::Integrity)?,
        state: serde_json::from_str(&r.get::<_, String>(1)?)?,
        revision: revision(r.get(2)?)?,
        outcome: r.get(3)?,
    })
}

fn decode_job(r: &Row<'_>) -> Result<Job> {
    Ok(Job {
        run: r
            .get::<_, String>(0)?
            .try_into()
            .map_err(|_| Error::Integrity)?,
        task: r
            .get::<_, String>(1)?
            .try_into()
            .map_err(|_| Error::Integrity)?,
        agent: r
            .get::<_, String>(2)?
            .try_into()
            .map_err(|_| Error::Integrity)?,
        generation: Generation::new(r.get(3)?).ok_or(Error::Integrity)?,
        state: serde_json::from_str(&r.get::<_, String>(4)?)?,
        revision: revision(r.get(5)?)?,
        released: r.get(6)?,
        interactive: r.get(7)?,
    })
}

pub(super) fn task(conn: &Connection, p: &str, id: &TaskId) -> Result<Task> {
    query(
        conn,
        &format!("{TASKS} AND id=?2"),
        params![p, id.as_str()],
        decode_task,
    )?
    .pop()
    .ok_or(Error::Missing)
}

pub(super) fn job(conn: &Connection, p: &str, id: &RunId) -> Result<Job> {
    query(
        conn,
        &format!("{JOBS} AND r.id=?2"),
        params![p, id.as_str()],
        decode_job,
    )?
    .pop()
    .ok_or(Error::Missing)
}

fn cursors(conn: &Connection, p: &str) -> Result<(Sequence, Sequence)> {
    query(
        conn,
        "SELECT cursor,floor FROM projects WHERE id=?",
        [p],
        |r| Ok((sequence(r.get(0)?)?, sequence(r.get(1)?)?)),
    )?
    .pop()
    .ok_or(Error::Missing)
}

impl Store {
    pub fn fixture_output(
        &self,
        project: &ProjectId,
        run: &RunId,
        generation: Generation,
    ) -> Result<Vec<String>> {
        let (project, run) = (project.clone(), run.clone());
        self.call(move |db| {
            use rusqlite::OptionalExtension;
            let raw:String=db.conn.query_row(
                "SELECT fixture_output FROM runs WHERE project=? AND id=? AND generation=? AND mode='managed'",
                params![project.as_str(),run.as_str(),generation.get()],|r|r.get(0)
            ).optional()?.ok_or(Error::Missing)?;
            Ok(serde_json::from_str(&raw)?)
        })
    }

    /// Only an interrupted operation can provide recovery evidence.
    pub fn fixture_guard(&self, project: &ProjectId, run: &RunId) -> Result<Option<[u8; 32]>> {
        let (project, run) = (project.clone(), run.clone());
        self.call(move |db| {
            Ok(db.conn.query_row(
                "SELECT fixture_guard FROM operations WHERE project=? AND run=? AND state='uncertain'",
                params![project.as_str(), run.as_str()],
                |row| row.get(0),
            )?)
        })
    }

    /// Read state and the matching high-water sequence in the same read transaction.
    pub fn snapshot(&self, project: &ProjectId) -> Result<Snapshot> {
        let project = project.clone();
        self.call(move |db| {
            let tx = db.conn.transaction()?;
            let p = project.as_str();
            let (cursor, _) = cursors(&tx, p)?;
            let agents=query(&tx,"SELECT id,display_name,pin_rank IS NOT NULL,revision
                FROM agents WHERE project=? ORDER BY pin_rank IS NULL,pin_rank,rowid",[p],|r|Ok(Agent{
                    id:r.get::<_,String>(0)?.try_into().map_err(|_|Error::Integrity)?,
                    name:r.get(1)?,pinned:r.get(2)?,revision:revision(r.get(3)?)?
                }))?;
            let tasks = query(&tx, &format!("{TASKS} ORDER BY id"), [p], decode_task)?;
            let jobs = query(&tx, &format!("{JOBS} ORDER BY r.rowid"), [p], decode_job)?;
            // Backup verification can read schema 1 before any migration.
            let version: u32 = tx.pragma_query_value(None, "user_version", |row| row.get(0))?;
            let legacy = if version >= 10 { " AND r.metadata IS NULL" } else { "" };
            let decisions = query(
                &tx,
                &format!("SELECT f.id,r.revision,f.scope,f.logical_key,r.content,r.source,r.actor,r.policy_digest
                FROM facts f JOIN fact_revisions r ON f.project=r.project AND f.id=r.fact
                WHERE f.project=? AND r.status='approved'{legacy} ORDER BY f.id"),
                [p],
                |r| {
                    Ok(Decision {
                        fact: r.get(0)?,
                        revision: revision(r.get(1)?)?,
                        scope: r.get(2)?,
                        key: r.get(3)?,
                        content: r.get(4)?,
                        source: r.get(5)?,
                        actor: r.get(6)?,
                        policy_digest: r.get(7)?,
                    })
                },
            )?;
            let needs_recovery = tx.prepare("SELECT 1 FROM operations WHERE project=? AND state='uncertain'")?.exists([p])?;
            Ok(Snapshot {
                cursor,
                agents,
                tasks,
                jobs,
                decisions,
                needs_recovery,
            })
        })
    }

    /// Replay strictly after `after`. An expired cursor, unknown future sequence
    /// or an internal gap requires a new snapshot. Never skip an event silently.
    pub fn replay(&self, project: &ProjectId, after: Sequence, limit: u16) -> Result<Page> {
        if !(1..=256).contains(&limit) {
            return Err(Error::Invalid);
        }
        let p = project.as_str().to_owned();
        self.call(move |db| {
            let tx = db.conn.transaction()?;
            let (head, floor) = cursors(&tx, &p)?;
            if after < floor || after > head {
                return Err(Error::Resync);
            }
            let events = query(
                &tx,
                "SELECT seq,revision,payload FROM events WHERE project=? AND seq>? ORDER BY seq LIMIT ?",
                params![p, after.get() as i64, limit],
                |r| {
                    Ok(Receipt {
                        seq: sequence(r.get(0)?)?,
                        revision: revision(r.get(1)?)?,
                        event: serde_json::from_str(&r.get::<_, String>(2)?)?,
                    })
                },
            )?;
            let want = (head.get() - after.get()).min(u64::from(limit));
            if events.len() as u64 != want || events.iter().enumerate().any(|(i, e)| e.seq.get() != after.get() + i as u64 + 1) {
                return Err(Error::Resync);
            }
            Ok(Page { head, events })
        })
    }
}
