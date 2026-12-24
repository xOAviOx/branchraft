//! Project-local facts. The daemon supplies a verified principal and the plan supplies scope.
use super::*;
use branchraft_domain::{
    Work,
    memory::{Briefing, Draft, Fact, Kind, Verdict},
};
use branchraft_policy::memory as policy;

fn now(tx: &Transaction<'_>) -> Result<u32> {
    Ok(tx.query_row("SELECT unixepoch()", [], |r| r.get(0))?)
}

fn task(tx: &Transaction<'_>, p: &str, id: &TaskId) -> Result<Work> {
    let raw: String = tx
        .query_row(
            "SELECT requirements FROM tasks WHERE project=? AND id=? AND plan IS NOT NULL",
            params![p, id.as_str()],
            |r| r.get(0),
        )
        .optional()?
        .ok_or(Error::Missing)?;
    Ok(serde_json::from_str(&raw)?)
}

fn records(tx: &Transaction<'_>, p: &str, review: Option<u32>) -> Result<Vec<Fact>> {
    let mut q = tx.prepare(
        "SELECT metadata,content,status,revision,reviewer,actor,source,created_at
        FROM fact_revisions WHERE project=? AND metadata IS NOT NULL AND forgotten=0
        AND (? OR (status='approved' AND (expires_at IS NULL OR expires_at>unixepoch())))
        ORDER BY rowid DESC LIMIT ? OFFSET ?",
    )?;
    let mut rows = q.query(params![
        p,
        review.is_some(),
        if review.is_some() { 16 } else { 513 },
        review.unwrap_or(0)
    ])?;
    let mut result = vec![];
    while let Some(row) = rows.next()? {
        let (mut draft, class, base, task): (Draft, String, String, Option<TaskId>) =
            serde_json::from_str(&row.get::<_, String>(0)?)?;
        draft.content = row.get(1)?;
        result.push(Fact {
            draft,
            class,
            base,
            task,
            status: row.get(2)?,
            revision: read::revision(row.get(3)?)?,
            reviewer: row.get(4)?,
            author: row.get(5)?,
            source: row.get(6)?,
            created_at: row.get(7)?,
        });
    }
    if result.len() > 512 {
        return Err(Error::Limit);
    }
    Ok(result)
}

pub(super) fn suggest(
    tx: &Transaction<'_>,
    p: &str,
    id: &TaskId,
    d: &Draft,
    author: &str,
    run: Option<&RunId>,
) -> Result<()> {
    let w = task(tx, p, id)?;
    let clock = now(tx)?;
    if !policy::valid(d) || d.expires_at.is_some_and(|at| at <= clock) {
        return Err(Error::Invalid);
    }
    let mut paths =
        tx.prepare("SELECT requirements FROM tasks WHERE project=? AND plan IS NOT NULL")?;
    let mut allowed = vec![];
    for row in paths.query_map([p], |r| r.get::<_, String>(0))? {
        allowed.extend(serde_json::from_str::<Work>(&row?)?.writes);
    }
    if !d
        .paths
        .iter()
        .all(|path| allowed.contains(path) && (run.is_none() || w.writes.contains(path)))
        || !d.paths.iter().any(|path| w.writes.contains(path))
    {
        return Err(Error::Denied);
    }
    let (plan, approved, _, _) = plans::latest(tx, p)?;
    if !approved
        || d.check
            .as_ref()
            .is_some_and(|check| !w.checks.contains(check) && !plan.combined_checks.contains(check))
    {
        return Err(Error::Denied);
    }
    let count: u32 = tx.query_row(
        "SELECT count(*) FROM fact_revisions
        WHERE project=? AND metadata IS NOT NULL AND status IN ('approved','proposed')",
        [p],
        |r| r.get(0),
    )?;
    if count >= 512 {
        return Err(Error::Limit);
    }
    let scope = run.map_or_else(|| "paths".to_string(), |_| format!("task/{}", id.as_str()));
    let prior: Option<String> = tx
        .query_row(
            "SELECT scope FROM facts WHERE project=? AND id=?",
            params![p, d.name],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(old) = prior {
        let mut blocked = tx.prepare(
            "SELECT 1 FROM fact_revisions
          WHERE project=? AND fact=?
             AND (metadata IS NULL OR forgotten=1 OR status='proposed')",
        )?;
        if old != scope || run.is_some() || blocked.exists(params![p, d.name])? {
            return Err(Error::KeyConflict);
        }
    } else {
        tx.execute(
            "INSERT INTO facts(project,id,scope,logical_key) VALUES(?1,?2,?3,?2)",
            params![p, d.name, scope],
        )?;
    }
    let (head,active):(u32,Option<u32>)=tx.query_row("SELECT coalesce(max(revision),0),max(revision) FILTER(WHERE status='approved') FROM fact_revisions
          WHERE project=? AND fact=?",params![p,d.name],|r|Ok((r.get(0)?,r.get(1)?)))?;
    if d.replaces.map(Revision::get) != active {
        return Err(Error::KeyConflict);
    }
    let base:String=tx.query_row("SELECT coalesce((SELECT base_oid FROM runs
        WHERE project=?1 AND task=?2 ORDER BY attempt DESC LIMIT 1),baseline_oid) FROM projects WHERE id=?1",params![p,id.as_str()],|r|r.get(0))?;
    let source = run.map_or_else(
        || format!("plan:{}", id.as_str()),
        |r| format!("run:{}", r.as_str()),
    );
    let mut meta = d.clone();
    meta.content.clear();
    let metadata = serde_json::to_string(&(meta, w.kind, base, run.map(|_| id)))?;
    let hash = Sha256::digest(serde_json::to_vec(d)?);
    tx.execute("INSERT INTO fact_revisions(project,fact,revision,predecessor,status,content,source,policy_digest,actor,metadata,expires_at)
        VALUES(?,?,?,?,'proposed',?,?,?,?,?,?)",params![p,d.name,head.checked_add(1).ok_or(Error::Limit)?,active,d.content,source,hash.as_slice(),author,metadata,d.expires_at])?;
    Ok(())
}

pub(super) fn note(
    tx: &Transaction<'_>,
    p: &str,
    job: &Job,
    name: &str,
    content: &str,
) -> Result<()> {
    let w = task(tx, p, &job.task)?;
    let d = Draft {
        name: name.into(),
        kind: Kind::Evidence,
        paths: w.writes,
        content: content.into(),
        symbol: None,
        check: None,
        replaces: None,
        expires_at: None,
    };
    suggest(tx, p, &job.task, &d, job.agent.as_str(), Some(&job.run))
}

pub(super) fn decide(
    tx: &Transaction<'_>,
    p: &str,
    name: &str,
    revision: Revision,
    v: Verdict,
    reviewer: &str,
) -> Result<()> {
    let rev = revision.get();
    let (status, prior, expired): (String, Option<u32>, bool) = tx
        .query_row(
            "SELECT status,predecessor,coalesce(expires_at<=unixepoch(),0) FROM fact_revisions
         WHERE project=? AND fact=? AND revision=? AND metadata IS NOT NULL AND forgotten=0",
            params![p, name, rev],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
        .ok_or(Error::Missing)?;
    if v == Verdict::Forget {
        if tx
            .prepare(
                "SELECT 1 FROM fact_revisions
          WHERE project=? AND fact=? AND revision>?",
            )?
            .exists(params![p, name, rev])?
        {
            return Err(Error::KeyConflict);
        }
        tx.execute("UPDATE fact_revisions SET content='',forgotten=1,status='expired',reviewer=coalesce(reviewer,?) WHERE project=? AND fact=?",params![reviewer,p,name])?;
    } else {
        if status != "proposed" || expired {
            return Err(Error::Denied);
        }
        let next = match (v, prior) {
            (Verdict::Approve, None) => "approved",
            (Verdict::Reject, _) => "rejected",
            (Verdict::Supersede, Some(old)) => {
                if tx.execute(
                    "UPDATE fact_revisions SET status='superseded'
                  WHERE project=? AND fact=? AND revision=? AND status='approved'
                  AND (expires_at IS NULL OR expires_at>unixepoch())",
                    params![p, name, old],
                )? != 1
                {
                    return Err(Error::KeyConflict);
                }
                "approved"
            }
            _ => return Err(Error::Denied),
        };
        tx.execute("UPDATE fact_revisions SET status=?,reviewer=? WHERE project=? AND fact=? AND revision=?",params![next,reviewer,p,name,rev])?;
    }
    refresh(tx, p)
}

fn build(tx: &Transaction<'_>, p: &str, run: &RunId, facts: Vec<Fact>) -> Result<Vec<Briefing>> {
    let job = read::job(tx, p, run)?;
    let w = task(tx, p, &job.task)?;
    let base: String = tx.query_row(
        "SELECT base_oid FROM runs WHERE project=? AND id=?",
        params![p, run.as_str()],
        |r| r.get(0),
    )?;
    policy::pages(&w, run, &base, policy::rank(facts, &w, now(tx)?, None)).ok_or(Error::Limit)
}

pub(super) fn pin(tx: &Transaction<'_>, p: &str, run: &RunId) -> Result<()> {
    replace(tx, p, run, records(tx, p, None)?, true)
}

fn replace(
    tx: &Transaction<'_>,
    p: &str,
    run: &RunId,
    facts: Vec<Fact>,
    initial: bool,
) -> Result<()> {
    let pages = build(tx, p, run, facts)?;
    let id = run.as_str();
    let old = tx
        .prepare("SELECT digest FROM briefing_pages WHERE project=? AND run=? ORDER BY page")?
        .query_map(params![p, id], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if old.iter().eq(pages.iter().map(|b| &b.digest)) {
        return Ok(());
    }
    let stale = !initial;
    let version: u32 = tx.query_row(
        "UPDATE runs SET memory_version=memory_version+1,memory_stale=?
        WHERE project=? AND id=? RETURNING memory_version",
        params![stale, p, id],
        |r| r.get(0),
    )?;
    tx.execute(
        "DELETE FROM run_context WHERE project=? AND run=?",
        params![p, id],
    )?;
    tx.execute(
        "DELETE FROM briefing_pages WHERE project=? AND run=?",
        params![p, id],
    )?;
    for page in pages {
        tx.execute(
            "INSERT INTO briefing_pages(project,run,page,digest,acknowledged) VALUES(?,?,?,?,?)",
            params![
                p,
                id,
                page.page,
                page.digest,
                initial && page.facts.is_empty()
            ],
        )?;
        for f in page.facts {
            tx.execute(
                "INSERT INTO run_context(project,run,fact,revision) VALUES(?,?,?,?)",
                params![p, id, f.draft.name, f.revision.get()],
            )?;
            tx.execute(
                "INSERT INTO context_history(project,run,version,fact,revision,page,digest)
                VALUES(?,?,?,?,?,?,?)",
                params![
                    p,
                    id,
                    version,
                    f.draft.name,
                    f.revision.get(),
                    page.page,
                    page.digest
                ],
            )?;
        }
    }
    if stale {
        tx.execute(
            "UPDATE candidates SET state='stale',revision=revision+1,updated_at=unixepoch()
          WHERE project=?1 AND state NOT IN ('promoted','rejected','stale') AND id IN
          (SELECT candidate FROM candidate_runs WHERE project=?1 AND run=?2)",
            params![p, id],
        )?;
    }
    Ok(())
}

fn refresh(tx: &Transaction<'_>, p: &str) -> Result<()> {
    let facts = records(tx, p, None)?;
    let runs = tx
        .prepare(
            "SELECT r.id FROM runs r JOIN tasks t ON t.project=r.project AND r.task=t.id
        WHERE r.project=? AND t.plan IS NOT NULL AND t.requirements IS NOT NULL",
        )?
        .query_map([p], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for id in runs {
        replace(
            tx,
            p,
            &id.try_into().map_err(|_| Error::Integrity)?,
            facts.clone(),
            false,
        )?;
    }
    Ok(())
}

fn expire(tx: &Transaction<'_>, p: &str) -> Result<()> {
    if tx.execute(
        "UPDATE fact_revisions SET status='expired'
        WHERE project=? AND expires_at<=unixepoch() AND status IN ('approved','proposed')",
        [p],
    )? > 0
    {
        refresh(tx, p)?;
    }
    Ok(())
}

pub(super) fn ready(tx: &Transaction<'_>, p: &str, id: &str) -> Result<bool> {
    expire(tx, p)?;
    Ok(!tx
        .prepare(
            "SELECT 1 FROM runs WHERE project=?1 AND id=?2 AND (memory_stale=1 OR EXISTS
        (SELECT 1 FROM briefing_pages WHERE project=?1 AND run=?2 AND acknowledged=0))",
        )?
        .exists(params![p, id])?)
}

pub(super) fn ack(tx: &Transaction<'_>, p: &str, run: &str, page: u16, digest: &str) -> Result<()> {
    expire(tx, p)?;
    let id = RunId::try_from(run.to_owned()).map_err(|_| Error::Invalid)?;
    let pages = build(tx, p, &id, records(tx, p, None)?)?;
    if !pages.iter().any(|b| {
        b.page == page && b.digest == digest && b.facts.iter().all(|f| f.status == "approved")
    }) {
        return Err(Error::Denied);
    }
    if tx.execute(
        "UPDATE briefing_pages SET acknowledged=1
        WHERE project=? AND run=? AND page=? AND digest=?",
        params![p, run, page, digest],
    )? != 1
    {
        return Err(Error::Denied);
    }
    tx.execute(
        "UPDATE runs SET memory_stale=0 WHERE project=?1 AND id=?2 AND NOT EXISTS(
        SELECT 1 FROM briefing_pages WHERE project=?1 AND run=?2 AND acknowledged=0)",
        params![p, run],
    )?;
    Ok(())
}

impl Store {
    /// Adopt pre-BR-09 plan runs exactly once. No process or Git writes.
    pub fn initialize_memory(&self, project: &ProjectId) -> Result<()> {
        let p = project.as_str().to_owned();
        self.call(move |db| {
            let tx = db.conn.transaction()?;
            expire(&tx,&p)?;
            let mut stmt=tx.prepare(
                "SELECT r.id FROM runs r JOIN tasks t ON t.project=r.project AND r.task=t.id
                 WHERE r.project=? AND r.memory_version=0 AND t.plan IS NOT NULL AND t.requirements IS NOT NULL"
            )?;
            let runs=stmt.query_map([&p],|r|r.get::<_,String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
            drop(stmt);
            for run in runs {
                pin(&tx,&p,&run.try_into().map_err(|_|Error::Integrity)?)?;
            }
            // Changed redaction rules require new receipts for affected runs.
            refresh(&tx,&p)?;
            tx.commit()?;
            Ok(())
        })
    }

    pub fn memory_inventory(&self, project: &ProjectId) -> Result<(u32, u32, u32)> {
        let p = project.as_str().to_owned();
        self.call(move |db| {
            let revisions = db.conn.query_row(
                "SELECT count(*) FROM fact_revisions WHERE project=?",
                [&p],
                |r| r.get(0),
            )?;
            let artifacts = db.conn.query_row(
                "SELECT count(*) FROM artifacts WHERE project=? AND present=1",
                [&p],
                |r| r.get(0),
            )?;
            let mut backups = 0;
            for entry in std::fs::read_dir(&db.home)? {
                let entry = entry?;
                let file = entry.file_name();
                let name = file.to_string_lossy();
                if name.starts_with("backup-v")
                    && name.ends_with(".sqlite3")
                    && entry.file_type()?.is_file()
                {
                    backups += 1;
                }
            }
            Ok((revisions, artifacts, backups))
        })
    }

    pub fn expire_memory(&self, project: &ProjectId) -> Result<()> {
        let p = project.as_str().to_owned();
        self.call(move |db| {
            if !db
                .conn
                .prepare(
                    "SELECT 1 FROM fact_revisions
                 WHERE project=? AND expires_at<=unixepoch() AND status IN ('approved','proposed')",
                )?
                .exists([&p])?
            {
                return Ok(());
            }
            let tx = db.conn.transaction()?;
            expire(&tx, &p)?;
            tx.commit()?;
            Ok(())
        })
    }

    pub fn review_memory(&self, project: &ProjectId, offset: u32) -> Result<Vec<Fact>> {
        let p = project.as_str().to_owned();
        self.call(move |db| {
            let tx = db.conn.transaction()?;
            expire(&tx, &p)?;
            let result = records(&tx, &p, Some(offset))?;
            tx.commit()?;
            Ok(result)
        })
    }

    pub fn scoped_search(
        &self,
        project: &ProjectId,
        run: &RunId,
        query: &str,
    ) -> Result<Vec<Fact>> {
        let (p, id, q) = (project.as_str().to_owned(), run.clone(), query.to_owned());
        self.call(move |db| {
            let tx = db.conn.transaction()?;
            expire(&tx, &p)?;
            let job = read::job(&tx, &p, &id)?;
            let w = task(&tx, &p, &job.task)?;
            let found = policy::rank(records(&tx, &p, None)?, &w, now(&tx)?, Some(&q))
                .into_iter()
                .take(8)
                .collect();
            tx.commit()?;
            Ok(found)
        })
    }

    pub fn briefing(&self, project: &ProjectId, run: &RunId) -> Result<Vec<Briefing>> {
        let (p, id) = (project.as_str().to_owned(), run.clone());
        self.call(move |db| {
            let tx = db.conn.transaction()?;
            expire(&tx,&p)?;
            let mut pages=build(&tx,&p,&id,records(&tx,&p,None)?)?;
            for b in &mut pages {
                (b.stale,b.acknowledged)=tx.query_row(
                    "SELECT r.memory_stale,b.acknowledged FROM briefing_pages b JOIN runs r ON b.project=r.project AND b.run=r.id
                    WHERE b.project=? AND b.run=? AND b.page=? AND b.digest=?",params![p, id.as_str(), b.page, b.digest],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )?;
            }
            tx.commit()?;
            Ok(pages)
        })
    }
}

pub struct HandoffEvidence {
    pub report: Option<String>,
    pub evidence: Vec<String>,
    pub checks: Vec<(String, String)>,
}

impl Store {
    pub fn handoff_evidence(&self, project: &ProjectId, run: &RunId) -> Result<HandoffEvidence> {
        let (p, id) = (project.as_str().to_owned(), run.as_str().to_owned());
        self.call(move |db| {
            let tx = db.conn.transaction()?;
            let report: Option<(String, String)> = tx
                .query_row(
                    "SELECT summary,evidence FROM run_reports WHERE project=? AND run=?",
                    params![p, id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let (report, evidence) = match report {
                Some((text, ids)) => (Some(text), serde_json::from_str(&ids)?),
                None => (None, vec![]),
            };
            // Until BR-11 links a check to an exact context version, never
            // reuse historical passes after any memory revision change.
            let checks = tx
                .prepare(
                    "SELECT command_id,
                CASE WHEN coalesce(c.context_version,1)!=memory_version THEN 'repeat required' ELSE status END
                FROM checks c JOIN runs r ON c.project=r.project AND c.run=r.id
                WHERE c.project=? AND c.run=? ORDER BY c.rowid DESC LIMIT 64",
                )?
                .query_map(params![p, id], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(HandoffEvidence {
                report,
                evidence,
                checks,
            })
        })
    }
}
