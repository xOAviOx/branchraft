//! Durable plan commands. The orchestrator validates graph semantics. This
//! transaction independently checks identity, approval, limits and live state.
use super::*;
use branchraft_domain::memory::{Draft, Verdict};
use branchraft_domain::{PlanId, PlanSpec, Work};

#[derive(Clone, Debug, Serialize)]
pub enum Control {
    Configure {
        task: TaskId,
        preference: Box<branchraft_domain::accounting::Preference>,
    },
    Charge(Box<branchraft_domain::accounting::Charge>),
    Suggest {
        task: TaskId,
        draft: Box<Draft>,
    },
    Decide {
        name: String,
        revision: Revision,
        verdict: Verdict,
    },
    Propose(PlanSpec),
    Approve(PlanId, Revision),
    Pause(bool),
    Cancel(TaskId),
    ApproveChild(TaskId),
    Fence {
        run: RunId,
        generation: Generation,
        reason: String,
    },
    Peer {
        run: RunId,
        generation: Generation,
        action: Peer,
    },
}

#[derive(Clone, Debug, Serialize)]
pub enum Peer {
    Acknowledge {
        page: u16,
        digest: String,
    },
    Send {
        recipient: AgentId,
        artifact: String,
        digest: String,
        client: MutationKey,
    },
    Ack(String),
    Child(Work),
    Memory {
        fact: String,
        content: String,
    },
    Result {
        summary: String,
        evidence: Vec<String>,
    },
    Quota,
}

pub struct Schedule {
    pub plan: PlanSpec,
    pub approved: bool,
    pub paused: bool,
    pub expired: bool,
    pub children: Vec<(Work, bool)>,
    pub runs: Vec<Progress>,
    pub reports: Vec<String>,
    pub tasks: Vec<Task>,
}

pub struct Progress {
    pub job: Job,
    pub base: String,
    pub frozen: Option<String>,
    pub reason: Option<String>,
    pub missed: bool,
    pub context_pending: bool,
}

pub struct Mail {
    pub id: String,
    pub sender: AgentId,
    pub body: String,
}

pub(super) fn latest(tx: &Transaction<'_>, p: &str) -> Result<(PlanSpec, bool, bool, bool)> {
    let (json, approved, paused, expired): (String, bool, bool, bool) = tx
        .query_row(
            "SELECT definition,approval_digest IS NOT NULL,paused,
        coalesce(started+json_extract(definition,'$.limits.maxWallSeconds')<=unixepoch(),0)
        FROM plans WHERE project=? AND definition IS NOT NULL ORDER BY revision DESC LIMIT 1",
            [p],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?
        .ok_or(Error::Missing)?;
    Ok((serde_json::from_str(&json)?, approved, paused, expired))
}

fn enqueue(tx: &Transaction<'_>, p: &str, plan: &PlanSpec, task: &Work) -> Result<()> {
    tx.execute("INSERT INTO tasks(project,id,plan,plan_revision,outcome,class,scope,requirements,ready_at,state,revision)
      VALUES(?,?,?,?,?,?,?,?,unixepoch(),'queued',3)",params![p,task.id.as_str(),plan.id.as_str(),plan.revision.get(),
      task.goal,task.kind,serde_json::to_string(&task.writes)?,serde_json::to_string(task)?])?;
    Ok(())
}
fn edges(tx: &Transaction<'_>, p: &str, task: &Work) -> Result<()> {
    for dep in &task.needs {
        tx.execute(
            "INSERT INTO task_edges(project,task,needs) VALUES(?,?,?)",
            params![p, task.id.as_str(), dep.as_str()],
        )?;
    }
    Ok(())
}

// Called inside the same transaction as every path claim and the operation.
pub(super) fn reserve(tx: &Transaction<'_>, p: &str, r: &trees::Reservation) -> Result<()> {
    let spec: Option<String> = tx
        .query_row(
            "SELECT requirements FROM tasks WHERE project=? AND id=? AND plan IS NOT NULL",
            params![p, r.task.as_str()],
            |row| row.get(0),
        )
        .optional()?;
    let Some(spec) = spec else {
        return if r.dependency.is_none() {
            Ok(())
        } else {
            Err(Error::Denied)
        };
    };
    let work: Work = serde_json::from_str(&spec)?;
    let (plan, approved, paused, expired) = latest(tx, p)?;
    if !approved || paused || expired || work.agent != r.agent || work.writes != r.scopes {
        return Err(Error::Denied);
    }
    let (count,live,total):(u16,u16,u16)=tx.query_row(
        "SELECT count(*) FILTER(WHERE project=?1),count(*) FILTER(WHERE project=?1 AND state IN ('starting','running','waiting','stopping')),
        count(*) FILTER(WHERE state IN ('preparing','starting','running','waiting','stopping')) FROM runs",
        [p],|row|Ok((row.get(0)?,row.get(1)?,row.get(2)?)))?;
    if count >= plan.limits.max_attempts || live >= plan.max_parallel.into() || total >= 4 {
        return Err(Error::Limit);
    }
    let mut parents = vec![];
    for dep in &work.needs {
        let frozen: String = tx
            .query_row(
                "SELECT frozen_oid FROM runs WHERE project=? AND task=? AND state='frozen'
            AND stop_reason IS NULL AND memory_stale=0 AND NOT EXISTS(SELECT 1 FROM briefing_pages b WHERE b.project=runs.project AND b.run=runs.id AND b.acknowledged=0) ORDER BY attempt DESC LIMIT 1",
                params![p, dep.as_str()],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(Error::Denied)?;
        parents.push(frozen);
    }
    match &r.dependency {
        None if parents.is_empty() => {}
        Some(d)
            if !parents.is_empty()
                && parents == d.parents
                && d.oid.len() == r.base.len()
                && d.oid.bytes().all(|b| b.is_ascii_hexdigit())
                && (parents.len() > 1 || parents[0] == d.oid) => {}
        _ => return Err(Error::Denied),
    }
    // Pending integration scopes cannot be inherited without a dependency.
    let mut stmt = tx.prepare(
        "SELECT r.task,c.scope FROM claims c JOIN runs r ON r.project=c.project AND r.id=c.run
        WHERE r.project=? AND r.state='frozen' AND r.stop_reason IS NULL",
    )?;
    for row in stmt.query_map([p], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })? {
        let (task, raw) = row?;
        let held = branchraft_domain::Scope::parse(&raw).ok_or(Error::Integrity)?;
        if !work
            .writes
            .iter()
            .any(|w| branchraft_domain::Scope::parse(w).is_some_and(|s| held.conflicts(&s)))
        {
            continue;
        }
        if !tx.prepare("WITH RECURSIVE deps(id) AS (SELECT needs FROM task_edges WHERE project=?1 AND task=?2
          UNION SELECT e.needs FROM task_edges e JOIN deps d ON e.task=d.id WHERE e.project=?1) SELECT 1 FROM deps WHERE id=?3")?
            .exists(params![p,work.id.as_str(),task])?{return Err(Error::ScopeBusy);}
    }
    Ok(())
}

pub(super) fn bind(tx: &Transaction<'_>, p: &str, r: &trees::Reservation) -> Result<()> {
    let changed = tx.execute("UPDATE runs SET last_beat=unixepoch(),
      parent=(SELECT parent FROM child_requests WHERE project=?1 AND id=?2 AND status='approved'),
      base_oid=coalesce(?4,base_oid)
      WHERE project=?1 AND id=?3 AND EXISTS(SELECT 1 FROM tasks WHERE project=?1 AND id=?2 AND plan IS NOT NULL)",
      params![p,r.task.as_str(),r.run.as_str(),r.dependency.as_ref().map(|d|&d.oid)])?;
    if changed == 1 {
        accounting::bind(tx, p, &r.task, &r.run)?;
        memory::pin(tx, p, &r.run)?;
    }
    Ok(())
}

fn active(tx: &Transaction<'_>, p: &str, run: &RunId, g: Generation) -> Result<Job> {
    let job = observed(tx, p, run, g)?;
    if job.state != RunState::Running
        || !tx
            .prepare(
                "SELECT 1 FROM runs WHERE project=? AND id=? AND stop_reason IS NULL
        AND last_beat>unixepoch()-20",
            )?
            .exists(params![p, run.as_str()])?
    {
        return Err(Error::Denied);
    }
    Ok(job)
}

fn stop(tx: &Transaction<'_>, p: &str, job: &Job, reason: &str) -> Result<()> {
    if job.state == RunState::Running {
        run_state(tx, p, job, RunState::Stopping)?;
    } else if job.state != RunState::Stopping {
        return Err(Error::Denied);
    }
    tx.execute(
        "UPDATE runs SET stop_reason=? WHERE project=? AND id=?",
        params![reason, p, job.run.as_str()],
    )?;
    Ok(())
}

fn cancel(tx: &Transaction<'_>, p: &str, task: &TaskId) -> Result<()> {
    let mut t = read::task(tx, p, task)?;
    if t.state == TaskState::Assigned {
        let id: String = tx.query_row(
            "SELECT id FROM runs WHERE project=? AND task=? ORDER BY attempt DESC LIMIT 1",
            params![p, task.as_str()],
            |r| r.get(0),
        )?;
        let job = read::job(tx, p, &id.try_into().map_err(|_| Error::Integrity)?)?;
        stop(tx, p, &job, "cancelled")?;
    } else if t.state != TaskState::Cancelled {
        let rev = t.revision;
        transition(tx, p, &mut t, Authority::Human, rev, TaskState::Cancelled)?;
        tx.execute(
            "UPDATE runs SET stop_reason='cancelled' WHERE project=? AND task=?",
            params![p, task.as_str()],
        )?;
    }
    Ok(())
}

pub(super) fn mutate_plan(
    tx: &Transaction<'_>,
    p: &str,
    actor: &Actor,
    cmd: &Control,
) -> Result<(Revision, Event)> {
    use Control::*;
    let authority = match cmd {
        Peer { .. } => Authority::Agent,
        Fence { .. } => Authority::Scheduler,
        _ => Authority::Human,
    };
    require(actor.authority, authority)?;
    if let Propose(plan) = cmd {
        match latest(tx, p) {
            Ok((prior, false, _, _))
                if prior.id == plan.id && prior.revision.next() == Some(plan.revision) => {}
            Err(Error::Missing) if plan.revision == Revision::FIRST => {}
            Ok((current, ..)) => return Err(Error::Stale(current.revision)),
            Err(e) => return Err(e),
        }
        tx.execute(
            "INSERT INTO plans(project,id,revision,definition) VALUES(?,?,?,?)",
            params![
                p,
                plan.id.as_str(),
                plan.revision.get(),
                serde_json::to_string(plan)?
            ],
        )?;
        return Ok((
            plan.revision,
            Event::Plan {
                plan: plan.id.clone(),
            },
        ));
    }
    let (plan, approved, _, expired) = latest(tx, p)?;
    match cmd {
        Suggest { task, draft } => memory::suggest(tx, p, task, draft, &actor.principal, None)?,
        Decide {
            name,
            revision,
            verdict,
        } => memory::decide(tx, p, name, *revision, *verdict, &actor.principal)?,
        Approve(id, rev) => {
            if plan.id != *id || plan.revision != *rev || approved {
                return Err(Error::Stale(plan.revision));
            }
            let digest = Sha256::digest(serde_json::to_vec(&plan)?);
            tx.execute("UPDATE plans SET approval_digest=hex(?),started=unixepoch() WHERE project=? AND id=? AND revision=?",
                params![digest.as_slice(),p,id.as_str(),rev.get()])?;
            for task in &plan.tasks {
                enqueue(tx, p, &plan, task)?;
            }
            for task in &plan.tasks {
                edges(tx, p, task)?;
            }
        }
        _ if !approved => return Err(Error::Denied),
        Configure { task, preference } => accounting::configure(tx, p, task, preference)?,
        Charge(charge) => accounting::record(tx, p, charge)?,
        Pause(paused) => {
            if expired && !paused {
                return Err(Error::Limit);
            }
            tx.execute(
                "UPDATE plans SET paused=? WHERE project=? AND approval_digest IS NOT NULL",
                params![*paused, p],
            )?;
        }
        Cancel(task) => {
            cancel(tx, p, task)?;
            let mut stmt=tx.prepare("SELECT c.id FROM child_requests c JOIN runs r ON r.id=c.parent AND r.project=c.project
                WHERE c.project=? AND r.task=? AND c.status='approved'")?;
            for child in stmt.query_map(params![p, task.as_str()], |r| r.get::<_, String>(0))? {
                cancel(tx, p, &child?.try_into().map_err(|_| Error::Integrity)?)?;
            }
            tx.execute("UPDATE child_requests SET status='cancelled' WHERE project=?1 AND status='pending' AND
            parent IN (SELECT id FROM runs WHERE project=?1 AND task=?2)",params![p,task.as_str()])?;
        }
        ApproveChild(task) => {
            let raw:String=tx.query_row("SELECT c.proposal FROM child_requests c JOIN runs r ON c.project=r.project AND c.parent=r.id
              WHERE c.project=? AND c.id=? AND c.status='pending' AND r.stop_reason IS NULL",params![p,task.as_str()],|r|r.get(0)).optional()?.ok_or(Error::Denied)?;
            let mut child: Work = serde_json::from_str(&raw)?;
            // Two children may inherit overlapping subsets. Serialize only
            // overlapping siblings in explicit human approval order.
            let sibling: Option<String> = tx
                .query_row(
                    "SELECT proposal FROM child_requests WHERE project=?1 AND status='approved' AND
                 parent=(SELECT parent FROM child_requests WHERE project=?1 AND id=?2)",
                    params![p, task.as_str()],
                    |row| row.get(0),
                )
                .optional()?;
            if let Some(sibling) = sibling {
                let other: Work = serde_json::from_str(&sibling)?;
                if other
                    .writes
                    .iter()
                    .filter_map(|w| branchraft_domain::Scope::parse(w))
                    .any(|s| {
                        child
                            .writes
                            .iter()
                            .filter_map(|w| branchraft_domain::Scope::parse(w))
                            .any(|w| w.conflicts(&s))
                    })
                {
                    child.needs.push(other.id);
                }
            }
            enqueue(tx, p, &plan, &child)?;
            edges(tx, p, &child)?;
            tx.execute(
                "UPDATE child_requests SET status='approved',proposal=? WHERE project=? AND id=?",
                params![serde_json::to_string(&child)?, p, task.as_str()],
            )?;
        }
        Fence {
            run,
            generation,
            reason,
        } => {
            let job = observed(tx, p, run, *generation)?;
            stop(tx, p, &job, reason)?;
        }
        Peer {
            run,
            generation,
            action,
        } => {
            if actor.principal != run.as_str() || expired {
                return Err(Error::Denied);
            }
            let job = active(tx, p, run, *generation)?;
            peer(tx, p, &job, action)?;
        }
        Propose(_) => unreachable!(),
    }
    Ok((plan.revision, Event::Plan { plan: plan.id }))
}

fn peer(tx: &Transaction<'_>, p: &str, job: &Job, action: &Peer) -> Result<()> {
    let run = job.run.as_str();
    if matches!(action, Peer::Result { .. } | Peer::Child(_)) && !memory::ready(tx, p, run)? {
        return Err(Error::Denied);
    }
    match action{
        Peer::Send{recipient,artifact,digest:_,client}=>{
            let recipient_run:String=tx.query_row("SELECT id FROM runs WHERE project=? AND agent=? AND state='running'
                AND last_beat>unixepoch()-20 AND stop_reason IS NULL",params![p,recipient.as_str()],|r|r.get(0)).optional()?.ok_or(Error::Denied)?;
            if recipient_run==run{return Err(Error::Denied);}
            tx.execute("INSERT INTO messages(project,id,sender,recipient,run,summary,body,client_id,sequence,expires_at,target_run)
                VALUES(?1,?2,?3,?4,?5,'Fixture message',?2,?6,(SELECT cursor+1 FROM projects WHERE id=?1),unixepoch()+604800,?7)",
                params![p,artifact,job.agent.as_str(),recipient.as_str(),run,client.as_str(),recipient_run])?;
        }
        Peer::Ack(id)=>{
            if tx.execute("UPDATE messages SET received_at=coalesce(received_at,unixepoch())
                WHERE project=? AND id=? AND target_run=? AND delivered_at IS NOT NULL AND expires_at>unixepoch()",
                params![p,id,run])?!=1{return Err(Error::Denied);}
        }
        Peer::Child(child)=>{
            if job.task==child.id||child.needs!=[job.task.clone()]||tx.prepare("SELECT 1 FROM runs WHERE project=? AND id=? AND parent IS NOT NULL")?.exists(params![p,run])?{return Err(Error::Denied);}
            if tx.query_row("SELECT count(*) FROM child_requests WHERE project=? AND parent=?",params![p,run],|r|r.get::<_,u32>(0))?>=2{return Err(Error::Limit);}
            if tx.prepare("SELECT 1 FROM tasks WHERE project=? AND id=?")?.exists(params![p,child.id.as_str()])?{return Err(Error::KeyConflict);}
            tx.execute("INSERT INTO child_requests(project,id,parent,proposal) VALUES(?,?,?,?)",params![p,child.id.as_str(),run,serde_json::to_string(child)?])?;
        }
        Peer::Acknowledge{page,digest}=>memory::ack(tx,p,run,*page,digest)?,
        Peer::Memory{fact,content}=>memory::note(tx,p,job,fact,content)?,

        Peer::Result{summary,evidence}=>{
            tx.execute("INSERT INTO run_reports(project,run,summary,evidence) VALUES(?,?,?,?)",
              params![p,run,summary,serde_json::to_string(evidence)?])?;
        }
        Peer::Quota=>{
            stop(tx,p,job,"quota")?;
            tx.execute("UPDATE plans SET paused=1 WHERE project=? AND approval_digest IS NOT NULL",[p])?;
        }
    }
    Ok(())
}

impl Store {
    pub fn schedule(&self, project: &ProjectId) -> Result<Schedule> {
        let p = project.as_str().to_owned();
        self.call(move|db|{
            let tx=db.conn.transaction()?;
            let (plan,approved,paused,expired)=latest(&tx,&p)?;
            let mut children=vec![];
            let mut stmt=tx.prepare("SELECT proposal,status='approved' FROM child_requests WHERE project=? AND status!='cancelled' ORDER BY rowid")?;
            for row in stmt.query_map([&p],|r|Ok((r.get::<_,String>(0)?,r.get(1)?)))?{
                let (raw,ok)=row?;children.push((serde_json::from_str(&raw)?,ok));
            }
            let mut runs=vec![];
            let mut stmt=tx.prepare("SELECT id,base_oid,frozen_oid,stop_reason,coalesce(last_beat<=unixepoch()-20,0),memory_stale OR EXISTS(SELECT 1 FROM briefing_pages b WHERE b.project=runs.project AND b.run=runs.id AND b.acknowledged=0) FROM runs WHERE project=? ORDER BY rowid")?;
            let mut rows=stmt.query([&p])?;
            while let Some(row)=rows.next()?{
                let id:String=row.get(0)?;
                runs.push(Progress{job:read::job(&tx,&p,&id.try_into().map_err(|_|Error::Integrity)?)?,
                    base:row.get(1)?,frozen:row.get(2)?,reason:row.get(3)?,missed:row.get(4)?,context_pending:row.get(5)?});
            }
            let mut tasks=vec![];
            let mut stmt=tx.prepare("SELECT id FROM tasks WHERE project=? ORDER BY ready_at,id")?;
            for task in stmt.query_map([&p],|r|r.get::<_,String>(0))?{
                tasks.push(read::task(&tx,&p,&task?.try_into().map_err(|_|Error::Integrity)?)?);
            }
            let reports=tx.prepare("SELECT run||' '||summary||' '||evidence FROM run_reports WHERE project=? ORDER BY rowid")?
              .query_map([p],|r|r.get(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(Schedule{plan,approved,paused,expired,children,runs,tasks,reports})
        })
    }

    pub fn heartbeat(
        &self,
        project: &ProjectId,
        run: &RunId,
        generation: Generation,
    ) -> Result<()> {
        let (p, r) = (project.as_str().to_owned(), run.as_str().to_owned());
        self.call(move |db| {
            if db.conn.execute(
                "UPDATE runs SET last_beat=unixepoch() WHERE project=? AND id=? AND generation=?
            AND state='running' AND stop_reason IS NULL AND last_beat>unixepoch()-20",
                params![p, r, generation.get()],
            )? != 1
            {
                return Err(Error::Denied);
            }
            Ok(())
        })
    }

    pub fn inbox(
        &self,
        project: &ProjectId,
        run: &RunId,
        generation: Generation,
    ) -> Result<Vec<Mail>> {
        let (p, run) = (project.as_str().to_owned(), run.clone());
        self.call(move|db|{
            let tx=db.conn.transaction()?;
            active(&tx,&p,&run,generation)?;
            let mut letters=vec![];
            {
                let mut stmt=tx.prepare("SELECT id,sender,body FROM messages WHERE project=? AND target_run=? AND received_at IS NULL
                  AND expires_at>unixepoch() AND body IS NOT NULL ORDER BY sequence LIMIT 12")?;
                let mut rows=stmt.query(params![p,run.as_str()])?;
                while let Some(r)=rows.next()?{
                    letters.push(Mail{id:r.get(0)?,sender:r.get::<_,String>(1)?.try_into().map_err(|_|Error::Integrity)?,body:r.get(2)?});
                }
            }
            tx.commit()?;
            Ok(letters)
        })
    }

    /// Mark only a completely retrieved page. The cache may be missing or
    /// corrupt, and reading it must happen outside the journal transaction.
    pub fn delivered(
        &self,
        project: &ProjectId,
        run: &RunId,
        generation: Generation,
        ids: Vec<String>,
    ) -> Result<()> {
        if ids.is_empty() {
            return Ok(());
        }
        if ids.len() > 12 {
            return Err(Error::Limit);
        }
        let (p, run) = (project.as_str().to_owned(), run.clone());
        self.call(move |db| {
            let tx = db.conn.transaction()?;
            active(&tx, &p, &run, generation)?;
            for id in ids {
                let count = tx.execute(
                    "UPDATE messages SET delivered_at=coalesce(delivered_at,unixepoch())
                     WHERE project=? AND id=? AND target_run=? AND received_at IS NULL
                     AND expires_at>unixepoch() AND body IS NOT NULL",
                    params![p, id, run.as_str()],
                )?;
                if count != 1 {
                    return Err(Error::Denied);
                }
            }
            tx.commit()?;
            Ok(())
        })
    }
}
