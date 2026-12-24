#[path = "accounting.rs"]
mod accounting;
#[path = "delivery.rs"]
pub mod delivery;
#[path = "memory.rs"]
pub mod memory;
#[path = "plans.rs"]
pub mod plans;
#[path = "trees.rs"]
pub mod trees;
use crate::{
    Error, Result, Store,
    read::{self, Job, Task},
};
use branchraft_domain::{
    AgentId, Authority, Generation, MutationKey, ProjectId, Revision, RunId, RunState, Sequence,
    TaskId, TaskState, Transition,
};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Trusted host metadata. Canonicalize and verify the checkout before registering it.
#[derive(Clone)]
pub struct Project {
    pub id: ProjectId,
    pub common_dir: String,
    pub device: String,
    pub baseline_oid: String,
    pub integration_ref: String,
}

/// Constructed by the authenticated daemon. Never deserialize this from the client.
#[derive(Clone)]
pub struct Actor {
    pub principal: String,
    pub authority: Authority,
}

/// Internal commands. Version the canonical encoding before changing existing fields.
#[derive(Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    Plan(plans::Control),
    ReserveTree(trees::Reservation),
    Worktree {
        run: RunId,
        generation: Generation,
        step: trees::TreeStep,
    },
    CreateAgent {
        agent: AgentId,
        name: String,
    },
    RenameAgent {
        agent: AgentId,
        expected: Revision,
        name: String,
    },
    PinAgent {
        agent: AgentId,
        expected: Revision,
        pinned: bool,
    },
    QueueFixture {
        task: TaskId,
    },
    LaunchFixture {
        task: TaskId,
        expected: Revision,
        run: RunId,
        agent: AgentId,
        interactive: bool,
    },
    ArmFixture {
        run: RunId,
        generation: Generation,
        guard: [u8; 32],
    },
    StopFixture {
        run: RunId,
        generation: Generation,
    },
    InterruptFixture {
        run: RunId,
        generation: Generation,
    },
    FinishFixture {
        output: Vec<String>,
        run: RunId,
        generation: Generation,
        success: bool,
        proof: [u8; 32],
    },
    CreateTask {
        task: TaskId,
        outcome: String,
    },
    Transition {
        task: TaskId,
        expected: Revision,
        next: TaskState,
    },
    ApproveDecision {
        fact: String,
        scope: String,
        key: String,
        expected: Option<Revision>,
        content: String,
        source: String,
        policy_digest: [u8; 32],
    },
    /// A durable intent for the offline fixture only. No provider is invoked here.
    PrepareStart {
        task: TaskId,
        expected: Revision,
        run: RunId,
        agent: AgentId,
        scope: String,
    },
    Started {
        run: RunId,
        generation: Generation,
    },
    /// Runtime has independently confirmed this exact writer stopped.
    ConfirmStopped {
        run: RunId,
        generation: Generation,
        proof: [u8; 32],
    },
}

/// Events contain references and state, never decision text, evidence or paths.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    Plan {
        plan: branchraft_domain::PlanId,
    },
    Agent {
        agent: AgentId,
        name: String,
        pinned: bool,
    },
    EvidenceMissing {
        candidate: branchraft_domain::CandidateId,
    },
    Task {
        task: TaskId,
        state: TaskState,
    },
    Decision {
        fact: String,
    },
    Run {
        run: RunId,
        generation: Generation,
        state: RunState,
        released: bool,
        task: TaskId,
        task_revision: Revision,
        task_state: TaskState,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Receipt {
    pub seq: Sequence,
    pub revision: Revision,
    pub event: Event,
}

/// Dispatch a side effect only on a fresh `Applied` start. A retry returns the
/// exact original receipt even after the job has changed state.
#[derive(Debug, PartialEq, Eq)]
pub enum Commit {
    Applied(Receipt),
    Replayed(Receipt),
}

pub(super) fn identifier(id: &str) -> Result<()> {
    if AgentId::try_from(id.to_owned()).is_err() {
        return Err(Error::Invalid);
    }
    Ok(())
}

fn text(value: &str) -> Result<()> {
    if value.trim().is_empty() || value.len() > 8192 || value.contains('\0') {
        return Err(Error::Invalid);
    }
    Ok(())
}

fn require(actual: Authority, expected: Authority) -> Result<()> {
    if actual != expected {
        return Err(Error::Denied);
    }
    Ok(())
}

impl Store {
    /// Establish a new project stream at sequence zero, or reopen the identical identity.
    pub fn register(&self, project: Project) -> Result<()> {
        self.call(move |db| {
            let Project {
                id,
                common_dir,
                device,
                baseline_oid,
                integration_ref,
            } = project;
            for s in [&common_dir, &device, &baseline_oid, &integration_ref] {
                text(s)?
            }
            let tx = db.conn.transaction()?;
            let args = params![
                id.as_str(),
                common_dir,
                device,
                baseline_oid,
                integration_ref
            ];
            tx.execute(
                "INSERT INTO projects(id,common_dir,device,baseline_oid,integration_ref)
                VALUES(?1,?2,?3,?4,?5) ON CONFLICT DO NOTHING",
                args,
            )?;
            if !tx
                .prepare(
                    "SELECT 1 FROM projects WHERE id=?1 AND common_dir=?2 AND device=?3
                AND baseline_oid=?4 AND integration_ref=?5",
                )?
                .exists(args)?
            {
                return Err(Error::KeyConflict);
            }
            tx.commit()?;
            Ok(())
        })
    }

    pub fn apply(
        &self,
        project: &ProjectId,
        actor: &Actor,
        key: &MutationKey,
        change: Change,
    ) -> Result<Commit> {
        identifier(&actor.principal)?;
        let role = match actor.authority {
            Authority::Human => "human",
            Authority::Scheduler => "scheduler",
            Authority::Runtime => "runtime",
            Authority::Verifier => "verifier",
            Authority::Integrator => "integrator",
            Authority::Agent => "agent",
        };
        let digest = Sha256::digest(serde_json::to_vec(&(1, role, &change))?);
        let (project, actor, key) = (project.clone(), actor.clone(), key.clone());
        self.call(move |db| {
            let tx = db.conn.transaction()?;
            let p = project.as_str();
            let identity = params![p, actor.principal, key.as_str()];
            let previous = tx
                .query_row("SELECT digest,result FROM operations WHERE project=?1 AND principal=?2 AND op_key=?3", identity, |r| {
                    Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, String>(1)?))
                })
                .optional()?;
            if let Some((old, result)) = previous {
                if old != digest.as_slice() {
                    // BR-06 v1 receipts include an observation of the source.
                    // Accept either historical flag only for an otherwise exact retry.
                    let Change::ReserveTree(mut observed) = change else {return Err(Error::KeyConflict);};
                    observed.dirty = !observed.dirty;
                    let prior=Sha256::digest(serde_json::to_vec(&(1,role,Change::ReserveTree(observed)))?);
                    if old != prior.as_slice(){return Err(Error::KeyConflict);}
                }
                return Ok(Commit::Replayed(serde_json::from_str(&result)?));
            }
            if !tx.prepare("SELECT 1 FROM projects WHERE id=?")?.exists([p])? {
                return Err(Error::Missing);
            }
            if !matches!(change, Change::Worktree {..} | Change::ConfirmStopped { .. } | Change::InterruptFixture { .. }
                | Change::StopFixture { .. } | Change::FinishFixture { .. }) && tx.prepare("SELECT 1 FROM operations WHERE project=? AND state='uncertain'")?.exists([p])? {
                return Err(Error::Recovery);
            }
            let pending = match &change {
                Change::ReserveTree(r)=> Some(r.run.as_str()),
                Change::PrepareStart { run, .. } | Change::LaunchFixture{run,..} => Some(run.as_str()),
                _ => None,
            };
            let (revision, event) = mutate(&tx, p, &actor, &change)?;
            let receipt = append(&tx, p, revision, event)?;
            tx.execute(
                "INSERT INTO operations(project,principal,op_key,digest,result,state,run)
                VALUES(?1,?2,?3,?4,?5,?6,?7)",
                params![
                    p,
                    actor.principal,
                    key.as_str(),
                    digest.as_slice(),
                    serde_json::to_string(&receipt)?,
                    if pending.is_some() { "pending" } else { "complete" },
                    pending
                ],
            )?;
            if matches!(change, Change::LaunchFixture { .. }) {
                tx.execute(
                    "UPDATE operations SET fixture_guard=zeroblob(32) WHERE project=? AND run=?",
                    params![p, pending],
                )?;
            }
            tx.commit()?;
            Ok(Commit::Applied(receipt))
        })
    }
}

pub(super) fn append(
    tx: &Transaction<'_>,
    p: &str,
    revision: Revision,
    event: Event,
) -> Result<Receipt> {
    let subject = match &event {
        Event::Plan { plan } => plan.as_str(),
        Event::Agent { agent, .. } => agent.as_str(),
        Event::EvidenceMissing { candidate } => candidate.as_str(),
        Event::Decision { fact } => fact.as_str(),
        Event::Task { task, .. } => task.as_str(),
        Event::Run { run, .. } => run.as_str(),
    };
    let n: i64 = tx.query_row(
        "UPDATE projects SET cursor=cursor+1 WHERE id=? RETURNING cursor",
        [p],
        |r| r.get(0),
    )?;
    tx.execute(
        "INSERT INTO events(project,seq,subject,revision,payload) VALUES(?1,?2,?3,?4,?5)",
        params![
            p,
            n,
            subject,
            revision.get(),
            serde_json::to_string(&event)?
        ],
    )?;
    Ok(Receipt {
        seq: read::sequence(n)?,
        revision,
        event,
    })
}

fn display_name(name: &str) -> Result<()> {
    text(name)?;
    if name.len() > 96
        || name.chars().any(|c| {
            c.is_control() || matches!(c,'<'|'>'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
    {
        return Err(Error::Invalid);
    }
    Ok(())
}

fn mutate(
    tx: &Transaction<'_>,
    p: &str,
    actor: &Actor,
    change: &Change,
) -> Result<(Revision, Event)> {
    use Change::*;
    let role = actor.authority;
    // Generic fixture callbacks must never release or change a Git writer.
    if let Started { run, .. }
    | ArmFixture { run, .. }
    | StopFixture { run, .. }
    | InterruptFixture { run, .. }
    | FinishFixture { run, .. }
    | ConfirmStopped { run, .. } = change
        && tx
            .prepare("SELECT 1 FROM worktrees WHERE project=? AND run=?")?
            .exists(params![p, run.as_str()])?
    {
        return Err(Error::Denied);
    }
    match change {
        Plan(cmd) => plans::mutate_plan(tx, p, actor, cmd),
        ReserveTree(reservation) => trees::allocate(tx, p, actor, reservation),
        Worktree {
            run,
            generation,
            step,
        } => trees::advance(tx, p, actor, run, *generation, step),
        CreateAgent { agent, name } => {
            require(role, Authority::Human)?;
            display_name(name)?;
            let count: u32 =
                tx.query_row("SELECT count(*) FROM agents WHERE project=?", [p], |r| {
                    r.get(0)
                })?;
            if count >= 256 {
                return Err(Error::Limit);
            }
            if tx.execute("INSERT INTO agents(project,id,display_name,role) VALUES(?,?,?,'fixture') ON CONFLICT DO NOTHING",
                params![p,agent.as_str(),name])?!=1{return Err(Error::KeyConflict)}
            Ok((
                Revision::FIRST,
                Event::Agent {
                    agent: agent.clone(),
                    name: name.clone(),
                    pinned: false,
                },
            ))
        }
        RenameAgent {
            agent, expected, ..
        }
        | PinAgent {
            agent, expected, ..
        } => {
            require(role, Authority::Human)?;
            let (mut name,mut pinned,raw)=tx.query_row("SELECT display_name,pin_rank IS NOT NULL,revision FROM agents WHERE project=? AND id=?",
                params![p,agent.as_str()],|r|Ok((r.get::<_,String>(0)?,r.get::<_,bool>(1)?,r.get(2)?))).optional()?.ok_or(Error::Missing)?;
            let current = read::revision(raw)?;
            if *expected != current {
                return Err(Error::Stale(current));
            }
            if let RenameAgent { name: next, .. } = change {
                display_name(next)?;
                name.clone_from(next);
            }
            if let PinAgent { pinned: next, .. } = change {
                pinned = *next;
            }
            let revision = current.next().ok_or(Error::Limit)?;
            tx.execute("UPDATE agents SET display_name=?,pin_rank=?,revision=?,updated_at=unixepoch() WHERE project=? AND id=?",
                params![name,pinned.then_some(1),revision.get(),p,agent.as_str()])?;
            Ok((
                revision,
                Event::Agent {
                    agent: agent.clone(),
                    name,
                    pinned,
                },
            ))
        }
        QueueFixture { task } => {
            require(role, Authority::Human)?;
            let count: u32 =
                tx.query_row("SELECT count(*) FROM tasks WHERE project=?", [p], |r| {
                    r.get(0)
                })?;
            if count >= 512 {
                return Err(Error::Limit);
            }
            if tx
                .prepare("SELECT 1 FROM tasks WHERE project=? AND id=?")?
                .exists(params![p, task.as_str()])?
            {
                return Err(Error::KeyConflict);
            }
            mutate(
                tx,
                p,
                actor,
                &CreateTask {
                    task: task.clone(),
                    outcome: "Approved local fixture".into(),
                },
            )?;
            let mut row = read::task(tx, p, task)?;
            transition(
                tx,
                p,
                &mut row,
                Authority::Human,
                Revision::FIRST,
                TaskState::Approved,
            )?;
            let approved = row.revision;
            transition(
                tx,
                p,
                &mut row,
                Authority::Scheduler,
                approved,
                TaskState::Queued,
            )?;
            Ok((
                row.revision,
                Event::Task {
                    task: task.clone(),
                    state: row.state,
                },
            ))
        }
        LaunchFixture {
            task,
            expected,
            run,
            agent,
            interactive,
        } => {
            require(role, Authority::Scheduler)?;
            if !tx
                .prepare("SELECT 1 FROM agents WHERE project=? AND id=? AND role='fixture'")?
                .exists(params![p, agent.as_str()])?
            {
                return Err(Error::Missing);
            }
            let (total, managed): (u32, u32) = tx.query_row(
                "SELECT count(*),count(*) FILTER (WHERE project=? AND mode='managed') FROM runs
                 WHERE state IN ('preparing','starting','running','waiting','stopping')",
                [p],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            if total >= 4 || (!interactive && managed >= 2) {
                return Err(Error::Busy);
            }
            mutate(
                tx,
                p,
                actor,
                &PrepareStart {
                    task: task.clone(),
                    expected: *expected,
                    run: run.clone(),
                    agent: agent.clone(),
                    scope: run.as_str().to_owned(),
                },
            )?;
            tx.execute(
                "UPDATE runs SET mode=?,state='preparing' WHERE project=? AND id=?",
                params![
                    if *interactive {
                        "interactive"
                    } else {
                        "managed"
                    },
                    p,
                    run.as_str()
                ],
            )?;
            changed(tx, p, run)
        }
        ArmFixture {
            run,
            generation,
            guard,
        } => {
            require(role, Authority::Runtime)?;
            let job = observed(tx, p, run, *generation)?;
            run_state(tx, p, &job, RunState::Starting)?;
            if *guard == [0; 32]
                || tx.execute(
                    "UPDATE operations SET fixture_guard=? WHERE project=? AND run=?
                 AND state='pending' AND fixture_guard=zeroblob(32)",
                    params![guard.as_slice(), p, run.as_str()],
                )? != 1
            {
                return Err(Error::Integrity);
            }
            changed(tx, p, run)
        }
        StopFixture { run, generation } => {
            require(role, Authority::Human)?;
            let job = observed(tx, p, run, *generation)?;
            run_state(tx, p, &job, RunState::Stopping)?;
            changed(tx, p, run)
        }
        InterruptFixture { run, generation } => {
            require(role, Authority::Runtime)?;
            let job = observed(tx, p, run, *generation)?;
            interrupt(tx, p, &job)?;
            changed(tx, p, run)
        }
        FinishFixture {
            output,
            run,
            generation,
            success,
            proof,
        } => {
            require(role, Authority::Runtime)?;
            let job = observed(tx, p, run, *generation)?;
            if job.state == RunState::Interrupted {
                return Err(Error::Denied);
            }
            if output.len() > 256
                || output
                    .iter()
                    .any(|line| line.len() > 160 || line.chars().any(char::is_control))
            {
                return Err(Error::Invalid);
            }
            if !output.is_empty() {
                if job.interactive {
                    return Err(Error::Invalid);
                }
                tx.execute(
                    "UPDATE runs SET fixture_output=? WHERE project=? AND id=?",
                    params![serde_json::to_string(output)?, p, run.as_str()],
                )?;
            }
            release(tx, p, &job, proof, *success)?;
            changed(tx, p, run)
        }
        CreateTask { task, outcome } => {
            require(role, Authority::Human)?;
            text(outcome)?;
            tx.execute(
                "INSERT INTO tasks(project,id,outcome,state,revision) VALUES(?1,?2,?3,'draft',1)",
                params![p, task.as_str(), outcome],
            )?;
            Ok((
                Revision::FIRST,
                Event::Task {
                    task: task.clone(),
                    state: TaskState::Draft,
                },
            ))
        }
        Transition {
            task,
            expected,
            next,
        } => {
            let mut current = read::task(tx, p, task)?;
            // Assignment, release and verification require separate, evidenced commands.
            if current.state == TaskState::Assigned
                || matches!(
                    next,
                    TaskState::Assigned
                        | TaskState::Checking
                        | TaskState::Review
                        | TaskState::Accepted
                )
            {
                return Err(Error::Denied);
            }
            transition(tx, p, &mut current, role, *expected, *next)?;
            Ok((
                current.revision,
                Event::Task {
                    task: task.clone(),
                    state: *next,
                },
            ))
        }
        ApproveDecision {
            fact,
            scope,
            key,
            expected,
            content,
            source,
            policy_digest,
        } => {
            require(role, Authority::Human)?;
            identifier(fact)?;
            for value in [scope, key, content, source] {
                text(value)?
            }
            let revision = if let Some(expected) = expected {
                let raw = tx
                    .query_row(
                        "SELECT r.revision FROM fact_revisions r JOIN facts f ON r.project=f.project AND r.fact=f.id
                    WHERE r.project=?1 AND r.fact=?2 AND f.scope=?3 AND f.logical_key=?4 AND r.status='approved' AND r.metadata IS NULL",
                        params![p, fact, scope, key],
                        |r| r.get(0),
                    )
                    .optional()?
                    .ok_or(Error::Missing)?;
                let current = read::revision(raw)?;
                if current != *expected {
                    return Err(Error::Stale(current));
                }
                tx.execute(
                    "UPDATE fact_revisions SET status='superseded' WHERE project=? AND fact=? AND status='approved'",
                    params![p, fact],
                )?;
                current.next().ok_or(Error::Limit)?
            } else {
                tx.execute(
                    "INSERT INTO facts(project,id,scope,logical_key) VALUES(?,?,?,?)",
                    params![p, fact, scope, key],
                )?;
                Revision::FIRST
            };
            tx.execute(
                "INSERT INTO fact_revisions(project,fact,revision,predecessor,status,content,source,policy_digest,actor)
                VALUES(?,?,?,?,'approved',?,?,?,?)",
                params![p, fact, revision.get(), expected.map(Revision::get), content, source, policy_digest, actor.principal],
            )?;
            Ok((revision, Event::Decision { fact: fact.clone() }))
        }
        PrepareStart {
            task,
            expected,
            run,
            agent,
            scope,
        } => {
            require(role, Authority::Scheduler)?;
            text(scope)?;
            let mut current = read::task(tx, p, task)?;
            transition(tx, p, &mut current, role, *expected, TaskState::Assigned)?;
            trees::available(tx, p, scope)?;
            if tx
                .prepare(
                    "SELECT 1 FROM runs WHERE project=? AND agent=?
                AND state IN ('preparing','starting','running','waiting','stopping')",
                )?
                .exists(params![p, agent.as_str()])?
            {
                return Err(Error::Busy);
            }
            tx.execute(
                "INSERT INTO agents(project,id,display_name,role) VALUES(?1,?2,?2,'fixture')
                ON CONFLICT(project,id) DO NOTHING",
                params![p, agent.as_str()],
            )?;
            let attempt: u32 = tx.query_row(
                "SELECT coalesce(max(attempt),0)+1 FROM runs WHERE project=? AND task=?",
                params![p, task.as_str()],
                |r| r.get(0),
            )?;
            tx.execute(
                "INSERT INTO runs(project,id,task,attempt,agent,generation,mode,provider,state,base_oid)
                SELECT ?1,?2,?3,?4,?5,?4,'managed','fixture','starting',baseline_oid FROM projects WHERE id=?1",
                params![p, run.as_str(), task.as_str(), attempt, agent.as_str()],
            )?;
            tx.execute(
                "INSERT INTO claims(project,run,scope,mode,generation) VALUES(?,?,?,'write',?)",
                params![p, run.as_str(), scope, attempt],
            )?;
            changed(tx, p, run)
        }
        Started { run, generation } => {
            require(role, Authority::Runtime)?;
            let job = observed(tx, p, run, *generation)?;
            run_state(tx, p, &job, RunState::Running)?;
            if tx.execute(
                "UPDATE operations SET state='complete',updated_at=unixepoch()
                WHERE project=? AND run=? AND state='pending'",
                params![p, run.as_str()],
            )? != 1
            {
                return Err(Error::Integrity);
            }
            changed(tx, p, run)
        }
        ConfirmStopped {
            run,
            generation,
            proof,
        } => {
            require(role, Authority::Runtime)?;
            let job = observed(tx, p, run, *generation)?;
            release(tx, p, &job, proof, false)?;
            changed(tx, p, run)
        }
    }
}

fn observed(tx: &Transaction<'_>, p: &str, run: &RunId, generation: Generation) -> Result<Job> {
    let job = read::job(tx, p, run)?;
    if generation != job.generation {
        return Err(Error::Denied);
    }
    Ok(job)
}

fn release(
    tx: &Transaction<'_>,
    p: &str,
    job: &Job,
    proof: &[u8; 32],
    success: bool,
) -> Result<()> {
    let run = &job.run;
    let generation = job.generation;
    if *proof == [0; 32] || job.released {
        return Err(Error::Denied);
    }
    if job.state != RunState::Interrupted {
        let state = if job.state == RunState::Stopping {
            RunState::Cancelled
        } else if success {
            RunState::Exited
        } else {
            RunState::Failed
        };
        run_state(tx, p, job, state)?;
    } else {
        tx.execute(
            "UPDATE runs SET revision=revision+1,updated_at=unixepoch() WHERE project=? AND id=?",
            params![p, run.as_str()],
        )?;
    }
    let mut task = read::task(tx, p, &job.task)?;
    let expected = task.revision;
    transition(
        tx,
        p,
        &mut task,
        Authority::Scheduler,
        expected,
        TaskState::Blocked,
    )?;
    if tx.execute(
        "UPDATE claims SET release_evidence=hex(?1)
                        WHERE project=?2 AND run=?3 AND generation=?4 AND release_evidence IS NULL",
        params![proof, p, run.as_str(), generation.get()],
    )? != 1
    {
        return Err(Error::Integrity);
    }
    if tx.execute(
        "UPDATE operations SET state=CASE WHEN ?4 THEN 'complete' ELSE 'aborted' END,resolution=?1,updated_at=unixepoch()
                        WHERE project=?2 AND run=?3 AND resolution IS NULL",
        params![proof, p, run.as_str(),success && job.state==RunState::Running],
    )? != 1
    {
        return Err(Error::Integrity);
    }

    Ok(())
}

fn transition(
    tx: &Transaction<'_>,
    p: &str,
    task: &mut Task,
    role: Authority,
    expected: Revision,
    next: TaskState,
) -> Result<()> {
    if task.revision != expected {
        return Err(Error::Stale(task.revision));
    }
    if !task.state.permits(role, next) {
        return Err(Error::Denied);
    }
    task.revision = expected.next().ok_or(Error::Limit)?;
    task.state = next;
    if tx.execute(
        "UPDATE tasks SET state=json_extract(?1,'$'), revision=?2, updated_at=unixepoch()
        WHERE project=?3 AND id=?4 AND revision=?5",
        params![
            serde_json::to_string(&next)?,
            task.revision.get(),
            p,
            task.id.as_str(),
            expected.get()
        ],
    )? != 1
    {
        return Err(Error::Integrity);
    }
    Ok(())
}

fn run_state(tx: &Transaction<'_>, p: &str, job: &Job, next: RunState) -> Result<()> {
    if !job.state.permits(Authority::Runtime, next) {
        return Err(Error::Denied);
    }
    if tx.execute(
        "UPDATE runs SET state=json_extract(?1,'$'),revision=revision+1,updated_at=unixepoch()
        WHERE project=?2 AND id=?3 AND revision=?4",
        params![
            serde_json::to_string(&next)?,
            p,
            job.run.as_str(),
            job.revision.get()
        ],
    )? != 1
    {
        return Err(Error::Integrity);
    }
    Ok(())
}

fn changed(tx: &Transaction<'_>, p: &str, run: &RunId) -> Result<(Revision, Event)> {
    let job = read::job(tx, p, run)?;
    let task = read::task(tx, p, &job.task)?;
    Ok((
        job.revision,
        Event::Run {
            run: run.clone(),
            generation: job.generation,
            state: job.state,
            released: job.released,
            task: task.id,
            task_revision: task.revision,
            task_state: task.state,
        },
    ))
}

fn interrupt(tx: &Transaction<'_>, p: &str, job: &Job) -> Result<()> {
    let run = &job.run;
    run_state(tx, p, job, RunState::Interrupted)?;
    if tx.execute(
        "UPDATE operations SET state='uncertain',updated_at=unixepoch()
            WHERE project=? AND run=? AND state IN ('pending','complete','uncertain')",
        params![p, run.as_str()],
    )? != 1
    {
        return Err(Error::Integrity);
    }
    Ok(())
}

/// An acknowledged start can also leave a live writer. Preserve all leases and
/// quarantine both cases exactly once, even across repeated recovery crashes.
pub(super) fn recover(conn: &mut Connection) -> Result<()> {
    let tx = conn.transaction()?;
    let rows = tx
        .prepare(
            "SELECT project,id FROM runs WHERE state IN ('preparing','starting','running','waiting','stopping')
            AND NOT EXISTS(SELECT 1 FROM operations o WHERE o.project=runs.project AND o.run=runs.id
              AND o.state='uncertain' AND o.proposed_oid IS NOT NULL AND runs.state='stopping')
            ORDER BY project,id",
        )?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (p, id) in rows {
        let run = RunId::try_from(id).map_err(|_| Error::Integrity)?;
        let job = read::job(&tx, &p, &run)?;
        interrupt(&tx, &p, &job)?;
        let (rev, event) = changed(&tx, &p, &run)?;
        append(&tx, &p, rev, event)?;
    }
    tx.commit()?;
    Ok(())
}
