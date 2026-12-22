//! Worktree journal. Filesystem and Git calls happen outside the writer.
use super::*;
use branchraft_domain::Scope;

#[derive(Clone, Debug, Serialize)]
pub struct DependencyBase {
    pub parents: Vec<String>,
    pub oid: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Reservation {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dependency: Option<DependencyBase>,
    pub task: TaskId,
    pub expected: Revision,
    pub agent: AgentId,
    pub run: RunId,
    pub path: String,
    pub base: String,
    pub scopes: Vec<String>,
    pub dirty: bool,
}

#[derive(Clone, Debug, Serialize)]
pub enum TreeStep {
    Ready { identity: String },
    Seal { oid: String },
    Frozen { oid: String },
    Hold { reason: String },
}

#[derive(Debug, PartialEq, Eq)]
pub enum Phase {
    Allocated,
    Ready,
    Sealing,
    Frozen,
    Held,
}

#[derive(Debug)]
pub struct Ownership {
    pub job: Job,
    pub path: String,
    pub owner: String,
    pub identity: Option<String>,
    pub base: String,
    pub proposed: Option<String>,
    pub scopes: Vec<String>,
    pub source_dirty: bool,
    pub phase: Phase,
    pub reason: Option<String>,
}

fn valid_oid(s: &str) -> bool {
    matches!(s.len(), 40 | 64) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

pub(super) fn available(tx: &Transaction<'_>, p: &str, scope: &str) -> Result<()> {
    let next = Scope::parse(scope).ok_or(Error::Invalid)?;
    let mut stmt = tx.prepare(
        "SELECT scope FROM claims WHERE project=? AND mode='write' AND release_evidence IS NULL",
    )?;
    for key in stmt.query_map([p], |row| row.get::<_, String>(0))? {
        let prior = Scope::parse(&key?).ok_or(Error::Recovery)?;
        if next.conflicts(&prior) {
            return Err(Error::ScopeBusy);
        }
    }
    Ok(())
}

pub(super) fn allocate(
    tx: &Transaction<'_>,
    p: &str,
    actor: &Actor,
    r: &Reservation,
) -> Result<(Revision, Event)> {
    require(actor.authority, Authority::Scheduler)?;
    if r.scopes.is_empty()
        || r.scopes.len() > 128
        || !valid_oid(&r.base)
        || !std::path::Path::new(&r.path).is_absolute()
    {
        return Err(Error::Invalid);
    }
    text(&r.path)?;
    if !tx
        .prepare("SELECT 1 FROM projects WHERE id=? AND baseline_oid=?")?
        .exists(params![p, r.base])?
    {
        return Err(Error::KeyConflict);
    }
    plans::reserve(tx, p, r)?;
    // Assignment and every claim share this transaction with the receipt.
    let receipt = mutate(
        tx,
        p,
        actor,
        &Change::PrepareStart {
            task: r.task.clone(),
            expected: r.expected,
            run: r.run.clone(),
            agent: r.agent.clone(),
            scope: r.scopes[0].clone(),
        },
    )?;
    plans::bind(tx, p, r)?;
    for scope in &r.scopes[1..] {
        available(tx, p, scope)?;
        tx.execute(
            "INSERT INTO claims(project,run,scope,mode,generation)
            SELECT project,id,?1,'write',generation FROM runs WHERE project=?2 AND id=?3",
            params![scope, p, r.run.as_str()],
        )?;
    }
    tx.execute(
        "INSERT INTO worktrees(project,run,path,owner_token,source_dirty,phase)
        VALUES(?,?,?,lower(hex(randomblob(24))),?,'allocated')",
        params![p, r.run.as_str(), r.path, r.dirty],
    )?;
    Ok(receipt)
}

pub(super) fn advance(
    tx: &Transaction<'_>,
    p: &str,
    actor: &Actor,
    run: &RunId,
    generation: Generation,
    step: &TreeStep,
) -> Result<(Revision, Event)> {
    require(actor.authority, Authority::Integrator)?;
    let job = observed(tx, p, run, generation)?;
    let id = run.as_str();
    let phase: String = tx
        .query_row(
            "SELECT phase FROM worktrees WHERE project=? AND run=?",
            params![p, id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or(Error::Missing)?;
    match step {
        TreeStep::Ready { identity } if phase == "allocated" && job.state == RunState::Starting => {
            text(identity)?;
            run_state(tx, p, &job, RunState::Running)?;
            tx.execute(
                "UPDATE worktrees SET phase='ready',identity=? WHERE project=? AND run=?",
                params![identity, p, id],
            )?;
            if tx.execute("UPDATE operations SET state='complete' WHERE project=? AND run=? AND state='pending'",params![p,id])?!=1{return Err(Error::Integrity);}
        }
        TreeStep::Hold { reason } if phase != "frozen" && phase != "held" => {
            identifier(reason)?;
            if job.state != RunState::Interrupted {
                interrupt(tx, p, &job)?;
            }
            tx.execute(
                "UPDATE worktrees SET phase='held',reason=? WHERE project=? AND run=?",
                params![reason, p, id],
            )?;
        }
        TreeStep::Seal { oid }
            if phase == "ready"
                && matches!(job.state, RunState::Running | RunState::Stopping)
                && valid_oid(oid) =>
        {
            if job.state == RunState::Running {
                run_state(tx, p, &job, RunState::Stopping)?;
            }
            tx.execute(
                "UPDATE worktrees SET phase='sealing' WHERE project=? AND run=?",
                params![p, id],
            )?;
            // A new private ref must not exist. Hold admission across its publication.
            if tx.execute(
                "UPDATE operations SET state='uncertain',expected_oid=?,proposed_oid=?
                WHERE project=? AND run=? AND state='complete' AND resolution IS NULL",
                params!["0".repeat(oid.len()), oid, p, id],
            )? != 1
            {
                return Err(Error::Integrity);
            }
        }
        TreeStep::Frozen { oid } if phase == "sealing" && valid_oid(oid) => {
            let proof = Sha256::digest(oid.as_bytes());
            if tx.execute("UPDATE operations SET state='complete',resolution=?,updated_at=unixepoch()
              WHERE project=? AND run=? AND state='uncertain' AND proposed_oid=? AND resolution IS NULL",
              params![proof.as_slice(),p,id,oid])?!=1{return Err(Error::Integrity);}
            if !job.state.permits(Authority::Integrator, RunState::Frozen) {
                return Err(Error::Denied);
            }
            tx.execute("UPDATE runs SET state='frozen',revision=revision+1,frozen_oid=?,updated_at=unixepoch()
              WHERE project=? AND id=?",params![oid,p,id])?;
            tx.execute(
                "UPDATE worktrees SET phase='frozen' WHERE project=? AND run=?",
                params![p, id],
            )?;
            if tx.execute("UPDATE claims SET release_evidence=? WHERE project=? AND run=? AND generation=? AND release_evidence IS NULL",
                params![oid,p,id,generation.get()])?==0{return Err(Error::Integrity);}
            let mut task = read::task(tx, p, &job.task)?;
            let expected = task.revision;
            let reason: Option<String> = tx.query_row(
                "SELECT stop_reason FROM runs WHERE project=? AND id=?",
                params![p, id],
                |row| row.get(0),
            )?;
            let next = match reason.as_deref() {
                Some("cancelled") => TaskState::Cancelled,
                Some(_) => TaskState::Blocked,
                None => TaskState::Checking,
            };
            transition(tx, p, &mut task, Authority::Scheduler, expected, next)?;
        }
        _ => return Err(Error::Denied),
    }
    changed(tx, p, run)
}

impl Store {
    pub fn worktrees(&self, project: &ProjectId) -> Result<Vec<Ownership>> {
        let project = project.clone();
        self.call(move|db|{
            let p=project.as_str();
            let tx=db.conn.transaction()?;
            let mut stmt=tx.prepare("SELECT w.run,w.path,w.owner_token,w.identity,w.source_dirty,w.phase,w.reason,
              r.base_oid,o.proposed_oid FROM worktrees w JOIN runs r ON w.project=r.project AND w.run=r.id
              JOIN operations o ON o.project=w.project AND o.run=w.run WHERE w.project=? ORDER BY w.rowid")?;
            let mut rows=stmt.query([p])?;
            let mut items=Vec::new();
            while let Some(r)=rows.next()?{
                let id=r.get::<_,String>(0)?;
                let run=RunId::try_from(id).map_err(|_|Error::Integrity)?;
                let job=read::job(&tx,p,&run)?;
                let phase=match r.get::<_,String>(5)?.as_str(){
                    _ if job.state==RunState::Interrupted=>Phase::Held,
                    "allocated"=>Phase::Allocated,"ready"=>Phase::Ready,
                    "sealing"=>Phase::Sealing,"frozen"=>Phase::Frozen,"held"=>Phase::Held,
                    _=>return Err(Error::Integrity),
                };
                let scopes=tx.prepare("SELECT scope FROM claims WHERE project=? AND run=? ORDER BY scope")?
                    .query_map(params![p,run.as_str()],|row|row.get(0))?.collect::<rusqlite::Result<_>>()?;
                items.push(Ownership{job,path:r.get(1)?,owner:r.get(2)?,identity:r.get(3)?,source_dirty:r.get(4)?,
                    phase,reason:r.get(6)?,base:r.get(7)?,proposed:r.get(8)?,scopes});
            }
            Ok(items)
        })
    }
}
