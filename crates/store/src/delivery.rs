//! Evidence and Git intent share the single project writer.
use super::*;
use branchraft_domain::{
    Work,
    delivery::{Proof, ShippingPolicy},
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeliveryInput {
    pub run: RunId,
    pub task: TaskId,
    pub oid: String,
    pub base: String,
    pub version: u32,
    pub work: Work,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeliveryInputs {
    pub context: String,
    pub policy: Option<ShippingPolicy>,
    pub revision: u32,
    pub paused: bool,
    pub automation: bool,
    pub repairs: u32,
    pub runs: Vec<DeliveryInput>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Verified {
    pub proof: Proof,
    pub inputs: DeliveryInputs,
    pub evidence: String,
    pub registry: String,
}
#[derive(Clone, Debug)]
pub struct Promotion {
    pub candidate: String,
    pub expected: String,
    pub proposed: String,
    pub state: String,
}

fn sha(bytes: impl AsRef<[u8]>) -> String {
    Sha256::digest(bytes.as_ref())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn inputs(tx: &Transaction<'_>, p: &str) -> Result<DeliveryInputs> {
    let (plan, approved, paused, expired) = plans::latest(tx, p)?;
    if !approved {
        return Err(Error::Denied);
    }
    let facts = tx
        .prepare(
            "SELECT fact,revision,status,content,metadata,expires_at,forgotten FROM fact_revisions
        WHERE project=? ORDER BY fact,revision",
        )?
        .query_map([p], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, u32>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, Option<u32>>(5)?,
                r.get::<_, bool>(6)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let context = sha(serde_json::to_vec(&(plan.clone(), &facts))?);
    let (content,revision):(Option<String>,u32)=tx.query_row("SELECT
        (SELECT content FROM fact_revisions WHERE project=?1 AND fact='shipping.threshold'
         AND status='approved' AND forgotten=0 AND (expires_at IS NULL OR expires_at>unixepoch())),
        coalesce((SELECT max(revision) FROM fact_revisions WHERE project=?1 AND fact='shipping.threshold'),0)",
        [p],|r|Ok((r.get(0)?,r.get(1)?)))?;
    let policy = match content.as_deref() {
        Some("Before coupons in cents.") => Some(ShippingPolicy::Before),
        Some("After coupons in cents.") => Some(ShippingPolicy::After),
        _ => None,
    };
    let settings: Option<(bool, u32)> = tx
        .query_row(
            "SELECT automation,repairs FROM delivery_settings WHERE project=?",
            [p],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let mut runs = vec![];
    for work in plan.tasks.iter() {
        let data:Option<(String,String,String,u32,String,Option<String>)>=tx.query_row(
            "SELECT id,base_oid,coalesce(frozen_oid,''),memory_version,state,stop_reason FROM runs WHERE project=? AND task=? ORDER BY attempt DESC LIMIT 1",
            params![p,work.id.as_str()],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?))).optional()?;
        if let Some((run, base, oid, version, state, reason)) = data {
            if state != "frozen" || reason.is_some() || oid.is_empty() {
                return Err(Error::Denied);
            }
            runs.push(DeliveryInput {
                run: run.try_into().map_err(|_| Error::Integrity)?,
                task: work.id.clone(),
                oid,
                base,
                version,
                work: work.clone(),
            });
        }
    }
    Ok(DeliveryInputs {
        context,
        policy,
        revision,
        paused: paused || expired,
        automation: settings.map(|s| s.0).unwrap_or(false),
        repairs: settings.map(|s| s.1).unwrap_or(0),
        runs,
    })
}
fn verified(tx: &Transaction<'_>, p: &str, id: &str) -> Result<Verified> {
    let (raw,state):(String,String)=tx.query_row(
        "SELECT d.payload,c.state FROM delivery_proofs d JOIN candidates c ON c.project=d.project AND c.id=d.candidate
         WHERE d.project=? AND d.candidate=?",params![p,id],|r|Ok((r.get(0)?,r.get(1)?))).optional()?.ok_or(Error::Missing)?;
    let mut v: Verified = serde_json::from_str(&raw)?;
    v.proof.state = state;
    Ok(v)
}
fn fresh(tx: &Transaction<'_>, p: &str, id: &str, digest: &str) -> Result<Verified> {
    let v = verified(tx, p, id)?;
    if v.proof.digest != digest || v.inputs.context != inputs(tx, p)?.context {
        return Err(Error::Denied);
    }
    let now = inputs(tx, p)?;
    if now
        .runs
        .iter()
        .map(|r| (&r.run, &r.oid))
        .collect::<Vec<_>>()
        != v.inputs
            .runs
            .iter()
            .map(|r| (&r.run, &r.oid))
            .collect::<Vec<_>>()
    {
        return Err(Error::Denied);
    }
    Ok(v)
}
impl Store {
    pub fn delivery_inputs(&self, project: &ProjectId) -> Result<DeliveryInputs> {
        let p = project.clone();
        self.call(move |db| inputs(&db.conn.transaction()?, p.as_str()))
    }
    pub fn delivery_owned(&self, project: &ProjectId) -> Result<bool> {
        let p = project.clone();
        self.call(move |db| {
            Ok(db
                .conn
                .prepare("SELECT 1 FROM delivery_targets WHERE project=? AND state='owned'")?
                .exists([p.as_str()])?)
        })
    }
    pub fn delivery_initializing(&self, project: &ProjectId) -> Result<Option<String>> {
        let p = project.clone();
        self.call(move |db| {
            Ok(db.conn.query_row(
            "SELECT baseline FROM delivery_targets WHERE project=? AND state='initializing'",
            [p.as_str()],|r|r.get(0)).optional()?)
        })
    }
    pub fn delivery_initialized(&self, project: &ProjectId) -> Result<()> {
        let p = project.clone();
        self.call(move|db|{
            db.conn.execute("UPDATE delivery_targets SET state='owned' WHERE project=? AND state='initializing'",[p.as_str()])?;
            Ok(())
        })
    }
    pub fn delivery_register(&self, project: &ProjectId, baseline: String) -> Result<()> {
        let p = project.clone();
        self.call(move|db|{
            db.conn.execute("INSERT INTO delivery_targets(project,baseline) SELECT id,? FROM projects WHERE id=? AND baseline_oid=? ON CONFLICT(project) DO NOTHING",
                params![baseline,p.as_str(),baseline])?;
            Ok(())
        })
    }
    pub fn delivery_receipt(
        &self,
        project: &ProjectId,
        key: MutationKey,
        digest: String,
    ) -> Result<Option<String>> {
        let p = project.clone();
        self.call(move |db| {
            let old: Option<(String, String)> = db
                .conn
                .query_row(
                    "SELECT digest,response FROM delivery_operations WHERE project=? AND op_key=?",
                    params![p.as_str(), key.as_str()],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            match old {
                None => Ok(None),
                Some((prior, body)) if prior == digest => Ok(Some(body)),
                _ => Err(Error::KeyConflict),
            }
        })
    }
    pub fn delivery_record_receipt(
        &self,
        project: &ProjectId,
        key: MutationKey,
        digest: String,
        response: String,
    ) -> Result<()> {
        let p = project.clone();
        self.call(move |db| {
            db.conn.execute(
                "INSERT INTO delivery_operations VALUES(?,?,?,?)",
                params![p.as_str(), key.as_str(), digest, response],
            )?;
            Ok(())
        })
    }
    pub fn delivery_save(&self, project: &ProjectId, v: Verified) -> Result<()> {
        let p = project.clone();
        self.call(move|db|{
            let tx=db.conn.transaction()?;
            if inputs(&tx,p.as_str())?.context!=v.inputs.context{return Err(Error::Denied);}
            let now=inputs(&tx,p.as_str())?;
            if now.runs.len()!=v.inputs.runs.len() || now.runs.iter().zip(&v.inputs.runs).any(|(a,b)|a.run!=b.run || a.oid!=b.oid){
                return Err(Error::Denied);
            }
            let q=&v.proof;
            tx.execute("INSERT INTO candidates(project,id,head_oid,candidate_oid,check_digest,policy_digest,manifest_digest,state)
              VALUES(?,?,?,?,?,?,?,'building')",params![p.as_str(),q.candidate,q.head,q.oid,v.registry,v.inputs.context,q.digest])?;
            for (n,r) in v.inputs.runs.iter().enumerate(){
                tx.execute("INSERT INTO candidate_runs VALUES(?,?,?,?)",params![p.as_str(),q.candidate,r.run.as_str(),n as u32])?;
                tx.execute("INSERT INTO candidate_context VALUES(?,?,?,?)",params![p.as_str(),q.candidate,r.run.as_str(),r.version])?;
            }
            tx.execute("INSERT INTO delivery_proofs VALUES(?,?,?,?,?,unixepoch())",params![p.as_str(),q.candidate,serde_json::to_string(&v)?,v.inputs.context,serde_json::to_string(&v.inputs.runs)?])?;
            let reports:Vec<branchraft_checks::Evidence>=serde_json::from_str(&v.evidence)?;
            for (i,report) in reports.iter().enumerate(){
                let bound=v.inputs.runs.get(i);
                for (n,c) in report.checks.iter().enumerate(){
                    let check_id=format!("{}_{}_{}",q.candidate,i,n);
                    tx.execute("INSERT INTO checks(project,id,candidate,run,command_id,input_digest,status,duration_ms,context_version)
                        VALUES(?,?,?,?,?,?,?,?,?)",
                        params![p.as_str(),check_id,if bound.is_some(){None}else{Some(&q.candidate)},
                            bound.map(|r|r.run.as_str()),c.id,q.digest,c.status.as_str(),c.duration_ms,bound.map(|r|r.version)])?;
                    if let Some(probe)=&report.probe {
                        tx.execute("INSERT INTO observations VALUES(?,?,?,?,?,?,?,unixepoch())",
                            params![p.as_str(),format!("{check_id}_probe"),check_id,probe.observer,probe.seed.to_string(),
                                serde_json::to_string(&probe.first)?,serde_json::to_string(probe)?])?;
                    }
                }
            }
            tx.execute("UPDATE candidates SET state=? WHERE project=? AND id=?",params![q.state,p.as_str(),q.candidate])?;
            append(&tx,p.as_str(),Revision::FIRST,Event::EvidenceMissing{candidate:q.candidate.clone().try_into().map_err(|_|Error::Invalid)?})?;
            tx.commit()?; Ok(())
        })
    }
    pub fn delivery_proof(
        &self,
        project: &ProjectId,
        id: Option<String>,
    ) -> Result<Option<Verified>> {
        let p = project.clone();
        self.call(move|db|{
            let tx=db.conn.transaction()?;
            let id=match id{Some(id)=>Some(id),None=>tx.query_row("SELECT candidate FROM delivery_proofs WHERE project=? ORDER BY rowid DESC LIMIT 1",
                [p.as_str()],|r|r.get(0)).optional()?};
            id.map(|id|verified(&tx,p.as_str(),&id)).transpose()
        })
    }
    pub fn delivery_fresh(
        &self,
        project: &ProjectId,
        id: String,
        digest: String,
    ) -> Result<Verified> {
        let p = project.clone();
        self.call(move |db| fresh(&db.conn.transaction()?, p.as_str(), &id, &digest))
    }
    pub fn delivery_approve(
        &self,
        project: &ProjectId,
        id: String,
        digest: String,
        automatic: bool,
    ) -> Result<()> {
        let p = project.clone();
        self.call(move |db| {
            let tx = db.conn.transaction()?;
            let v = fresh(&tx, p.as_str(), &id, &digest)?;
            let i = inputs(&tx, p.as_str())?;
            if v.proof.state != "eligible" || i.paused || (automatic && !i.automation) {
                return Err(Error::Denied);
            }
            tx.execute(
                "INSERT INTO approvals(project,candidate,actor,evidence_digest) VALUES(?,?,?,?)",
                params![
                    p.as_str(),
                    id,
                    if automatic { "local-policy" } else { "owner" },
                    digest
                ],
            )?;
            tx.execute(
                "UPDATE candidates SET state='approved' WHERE project=? AND id=?",
                params![p.as_str(), id],
            )?;
            tx.commit()?;
            Ok(())
        })
    }
    pub fn delivery_intent(
        &self,
        project: &ProjectId,
        id: String,
        digest: String,
    ) -> Result<Verified> {
        let p = project.clone();
        self.call(move|db|{
            let tx=db.conn.transaction()?;
            let v=fresh(&tx,p.as_str(),&id,&digest)?;
            if v.proof.state!="approved" || inputs(&tx,p.as_str())?.paused{return Err(Error::Denied);}
            if !tx.prepare("SELECT 1 FROM approvals WHERE project=? AND candidate=? AND evidence_digest=?")?.exists(params![p.as_str(),id,digest])?{
                return Err(Error::Denied);
            }
            if tx.prepare("SELECT 1 FROM promotions WHERE project=? AND state='pending'")?.exists([p.as_str()])?{return Err(Error::Recovery);}
            tx.execute("INSERT INTO promotions VALUES(?,?,?,?,'pending') ON CONFLICT(project,candidate) DO UPDATE SET state='pending'",
                params![p.as_str(),id,v.proof.head,v.proof.oid])?;
            tx.commit()?;Ok(v)
        })
    }
    pub fn delivery_promotions(&self, project: &ProjectId) -> Result<Vec<Promotion>> {
        let p = project.clone();
        self.call(move|db|{
            Ok(db.conn.prepare("SELECT candidate,expected,proposed,state FROM promotions WHERE project=? AND state='pending'")?
              .query_map([p.as_str()],|r|Ok(Promotion{candidate:r.get(0)?,expected:r.get(1)?,proposed:r.get(2)?,state:r.get(3)?}))?
              .collect::<rusqlite::Result<Vec<_>>>()?)
        })
    }
    pub fn delivery_finish(
        &self,
        project: &ProjectId,
        id: String,
        at_candidate: bool,
    ) -> Result<()> {
        let p = project.clone();
        self.call(move |db| {
            let tx = db.conn.transaction()?;
            let v = verified(&tx, p.as_str(), &id)?;
            let pending = tx
                .prepare(
                    "SELECT 1 FROM promotions WHERE project=? AND candidate=? AND state='pending'",
                )?
                .exists(params![p.as_str(), id])?;
            if !pending {
                return Err(Error::Denied);
            }
            tx.execute(
                "UPDATE promotions SET state=? WHERE project=? AND candidate=?",
                params![
                    if at_candidate { "complete" } else { "held" },
                    p.as_str(),
                    id
                ],
            )?;
            if at_candidate {
                // An already observed CAS is finalized even if policy changed
                // after the external effect. Preserve the historical proof.
                tx.execute(
                    "UPDATE candidates SET state='promoted' WHERE project=? AND id=?",
                    params![p.as_str(), id],
                )?;
                for r in &v.inputs.runs {
                    let mut task = read::task(&tx, p.as_str(), &r.task)?;
                    if task.state == TaskState::Checking {
                        let rev = task.revision;
                        transition(
                            &tx,
                            p.as_str(),
                            &mut task,
                            Authority::Verifier,
                            rev,
                            TaskState::Review,
                        )?;
                    }
                    if task.state == TaskState::Review {
                        let rev = task.revision;
                        transition(
                            &tx,
                            p.as_str(),
                            &mut task,
                            Authority::Integrator,
                            rev,
                            TaskState::Accepted,
                        )?;
                        append(
                            &tx,
                            p.as_str(),
                            task.revision,
                            Event::Task {
                                task: task.id,
                                state: task.state,
                            },
                        )?;
                    }
                }
            } else {
                tx.execute(
                    "DELETE FROM approvals WHERE project=? AND candidate=?",
                    params![p.as_str(), id],
                )?;
                tx.execute(
                    "UPDATE candidates SET state='stale' WHERE project=? AND id=?",
                    params![p.as_str(), id],
                )?;
                tx.execute("UPDATE plans SET paused=1 WHERE project=?", [p.as_str()])?;
            }
            tx.commit()?;
            Ok(())
        })
    }
    pub fn delivery_choose(
        &self,
        project: &ProjectId,
        id: String,
        digest: String,
        policy: ShippingPolicy,
    ) -> Result<()> {
        let p = project.clone();
        self.call(move|db|{
            let tx=db.conn.transaction()?;
            let v=fresh(&tx,p.as_str(),&id,&digest)?;
            if v.proof.state=="promoted" || inputs(&tx,p.as_str())?.paused{return Err(Error::Denied);}
            let old:Option<u32>=tx.query_row("SELECT max(revision) FROM fact_revisions WHERE project=? AND fact='shipping.threshold' AND status='approved'",
                [p.as_str()],|r|r.get(0))?;
            let task=v.inputs.runs.first().ok_or(Error::Missing)?.task.clone();
            let draft=branchraft_domain::memory::Draft{
                name:"shipping.threshold".into(),kind:branchraft_domain::memory::Kind::BusinessRule,
                content:format!("{} coupons in cents.",if policy==ShippingPolicy::Before{"Before"}else{"After"}),
                paths:vec!["src/cart.ts".into(),"src/quote.ts".into()],
                replaces:old.and_then(Revision::new),symbol:None,check:Some("shipping-policy".into()),expires_at:None,
            };
            memory::suggest(&tx,p.as_str(),&task,&draft,"owner",None)?;
            let revision=tx.query_row("SELECT max(revision) FROM fact_revisions WHERE project=? AND fact='shipping.threshold'",[p.as_str()],|r|r.get(0))?;
            memory::decide(&tx,p.as_str(),"shipping.threshold",Revision::new(revision).ok_or(Error::Integrity)?,
                if old.is_some(){branchraft_domain::memory::Verdict::Supersede}else{branchraft_domain::memory::Verdict::Approve},"owner")?;
            tx.commit()?;Ok(())
        })
    }
    pub fn delivery_no_progress(&self, project: &ProjectId, oid: String) -> Result<bool> {
        let p = project.clone();
        self.call(move |db| {
            Ok(db
                .conn
                .prepare(
                    "SELECT 1 FROM delivery_settings WHERE project=? AND repairs>0 AND last_tree=?",
                )?
                .exists(params![p.as_str(), oid])?)
        })
    }
    pub fn delivery_automation(&self, project: &ProjectId, enabled: bool) -> Result<()> {
        let p = project.clone();
        self.call(move|db|{
            db.conn.execute("INSERT INTO delivery_settings(project,automation) VALUES(?,?) ON CONFLICT(project) DO UPDATE SET automation=excluded.automation",
                params![p.as_str(),enabled])?;Ok(())
        })
    }
    pub fn delivery_repair_start(
        &self,
        project: &ProjectId,
        id: String,
        digest: String,
    ) -> Result<ShippingPolicy> {
        let p = project.clone();
        self.call(move |db| {
            let tx = db.conn.transaction()?;
            let v = fresh(&tx, p.as_str(), &id, &digest)?;
            let i = inputs(&tx, p.as_str())?;
            let policy = i.policy.ok_or(Error::Denied)?;
            let (plan, _, _, _) = plans::latest(&tx, p.as_str())?;
            if i.paused
                || i.repairs >= u32::from(plan.limits.max_repairs)
                || !matches!(v.proof.state.as_str(), "rejected" | "inconclusive")
            {
                return Err(Error::Denied);
            }
            tx.execute(
                "INSERT INTO delivery_settings(project,repairs,last_tree) VALUES(?,1,?)
                ON CONFLICT(project) DO UPDATE SET repairs=repairs+1,last_tree=excluded.last_tree",
                params![p.as_str(), v.proof.oid],
            )?;
            for r in &i.runs {
                tx.execute(
                    "UPDATE runs SET stop_reason='repair' WHERE project=? AND id=?",
                    params![p.as_str(), r.run.as_str()],
                )?;
                let mut t = read::task(&tx, p.as_str(), &r.task)?;
                if t.state != TaskState::Checking {
                    return Err(Error::Denied);
                }
                let rev = t.revision;
                transition(
                    &tx,
                    p.as_str(),
                    &mut t,
                    Authority::Scheduler,
                    rev,
                    TaskState::Blocked,
                )?;
                let rev = t.revision;
                transition(
                    &tx,
                    p.as_str(),
                    &mut t,
                    Authority::Scheduler,
                    rev,
                    TaskState::Queued,
                )?;
                tx.execute(
                    "UPDATE tasks SET ready_at=unixepoch() WHERE project=? AND id=?",
                    params![p.as_str(), t.id.as_str()],
                )?;
            }
            tx.commit()?;
            Ok(policy)
        })
    }
}
