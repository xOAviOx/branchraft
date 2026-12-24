//! Project-local, fixture-only routing. The journal serializes admission,
//! preference changes and evidence imports with the plan itself.
use super::*;
use branchraft_domain::{TokenCount, accounting as a, meter};
use branchraft_policy::{routing, usage};

fn parse<T: TryFrom<String>>(s: String) -> Result<T> {
    s.try_into().map_err(|_| Error::Integrity)
}

fn observe(
    tx: &Transaction<'_>,
    p: &str,
    run: &RunId,
    g: Generation,
    card: Option<&a::Rates>,
    complete: bool,
) -> Result<a::Observation> {
    let (samples, _) = crate::usage::load(tx, p, run, g)?;
    let reading = meter::allocation(&samples).ok_or(Error::Integrity)?;
    let t = reading.tokens;
    let n = |x: u64| parse::<TokenCount>(x.to_string());
    let estimate = if let Some(v) = reading.estimate_usd_micros {
        Some((
            usage::units(v).ok_or(Error::Integrity)?,
            "provider".to_owned(),
        ))
    } else {
        t.zip(card).and_then(|(tokens, c)| {
            if c.currency.as_str() != "USD" {
                return None;
            }
            usage::price(tokens, c).map(|amount| (amount, format!("rate:{}", c.version)))
        })
    };
    let (estimate_usd_micros, estimate_source) = estimate.unzip();
    Ok(a::Observation {
        records: samples.len() as u16,
        source: samples.first().map(|s| s.source.label().to_owned()),
        input: t.map(|t| n(t.input)).transpose()?,
        cached: t.map(|t| n(t.cached)).transpose()?,
        cache_write: t.map(|t| n(t.cache_write)).transpose()?,
        output: t.map(|t| n(t.output)).transpose()?,
        reasoning: t.and_then(|t| t.reasoning).map(n).transpose()?,
        incomplete: t.is_none() || !complete,
        estimate_usd_micros,
        estimate_source,
    })
}

fn chosen(d: &a::Decision) -> Result<&a::Profile> {
    let id = d
        .selected
        .as_ref()
        .ok_or(if d.preference.cap_usd_micros.is_some() {
            Error::RouteHeld
        } else {
            Error::Unavailable
        })?;
    d.ranked
        .iter()
        .find(|r| &r.profile.id == id)
        .map(|r| &r.profile)
        .ok_or(Error::Integrity)
}

fn attempts(tx: &Transaction<'_>, p: &str) -> Result<Vec<a::Attempt>> {
    use a::Outcome::*;
    let mut stmt = tx.prepare(
        "SELECT r.id,r.task,r.agent,r.generation,r.attempt,r.created_at,t.ready_at,t.class,t.state,
            d.decision,coalesce(d.decisions,0),f.finished,f.state,coalesce(f.reason,r.stop_reason),
            r.provider,r.mode, r.attempt=max(r.attempt) OVER(PARTITION BY r.task)
         FROM runs r JOIN tasks t ON t.project=r.project AND t.id=r.task
         LEFT JOIN routes d ON d.project=r.project AND d.run=r.id
         LEFT JOIN run_finishes f ON f.project=r.project AND f.run=r.id
         WHERE r.project=? AND t.plan IS NOT NULL ORDER BY r.rowid LIMIT 257",
    )?;
    let mut rows = stmt.query([p])?;
    let mut out = vec![];
    while let Some(r) = rows.next()? {
        if out.len() >= 256 {
            return Err(Error::Limit);
        }
        let run: RunId = parse(r.get(0)?)?;
        let generation = Generation::new(r.get(3)?).ok_or(Error::Integrity)?;
        let started: u32 = r.get(5)?;
        let task_state: String = r.get(8)?;
        let route: Option<a::Decision> = r
            .get::<_, Option<String>>(9)?
            .map(|s| serde_json::from_str(&s))
            .transpose()?;
        let profile = route.as_ref().map(chosen).transpose()?;
        let finished: Option<u32> = r.get(11)?;
        let state: Option<String> = r.get(12)?;
        let reason: Option<String> = r.get(13)?;
        let last: bool = r.get(16)?;
        let outcome = match (reason.as_deref(), state.as_deref()) {
            (Some("quota"), _) => Quota,
            (Some("repair"), _) => Failed,
            (Some("cancelled"), _) | (_, Some("cancelled")) => Cancelled,
            (Some(_), _) | (_, Some("interrupted")) => Interrupted,
            (_, Some("failed")) => Failed,
            (None, Some("frozen")) if last && task_state == "accepted" => Accepted,
            (None, Some("frozen")) if last && task_state == "failed" => Failed,
            (None, Some("frozen")) => Frozen,
            (_, Some("exited")) => Interrupted,
            _ => Active,
        };
        let usage = observe(
            tx,
            p,
            &run,
            generation,
            profile.and_then(|c| c.rates.as_ref()),
            matches!(outcome, Frozen | Accepted),
        )?;
        let (profile, provider, model, mode) = match profile {
            Some(c) => (
                c.id.clone(),
                c.provider.clone(),
                c.model.clone(),
                c.mode.clone(),
            ),
            None => (
                parse("legacy".to_owned())?,
                r.get(14)?,
                "unknown".to_owned(),
                r.get(15)?,
            ),
        };
        out.push(a::Attempt {
            run,
            task: parse(r.get(1)?)?,
            agent: parse(r.get(2)?)?,
            attempt: r.get(4)?,
            started,
            queue_seconds: r
                .get::<_, Option<u32>>(6)?
                .and_then(|ready| started.checked_sub(ready)),
            elapsed_seconds: finished.and_then(|end| end.checked_sub(started)),
            class: r.get(7)?,
            human_decisions: r.get(10)?,
            review: false,
            outcome,
            usage,
            profile,
            provider,
            model,
            mode,
        });
    }
    Ok(out)
}

fn charges(tx: &Transaction<'_>, p: &str, period: &a::Interval) -> Result<Vec<a::Charge>> {
    let mut stmt=tx.prepare("SELECT source,reconciliation_ref,run,currency,amount_micros,corrects
        FROM charges WHERE project=? AND basis='confirmed'
        AND (run IS NOT NULL OR (coalesce(original_time,created_at)>=? AND coalesce(original_time,created_at)<?))
        ORDER BY rowid LIMIT 513")?;
    let mut rows = stmt.query(params![p, period.from, period.until])?;
    let mut out = vec![];
    while let Some(r) = rows.next()? {
        if out.len() >= 512 {
            return Err(Error::Limit);
        }
        out.push(a::Charge {
            source: parse(r.get(0)?)?,
            reference: parse(r.get(1)?)?,
            run: r.get::<_, Option<String>>(2)?.map(parse).transpose()?,
            currency: parse(r.get(3)?)?,
            amount_micros: parse(r.get::<_, i64>(4)?.to_string())?,
            corrects: r.get::<_, Option<String>>(5)?.map(parse).transpose()?,
        });
    }
    Ok(out)
}

pub(super) fn record(tx: &Transaction<'_>, p: &str, c: &a::Charge) -> Result<()> {
    let mut ledger = charges(tx, p, &a::Interval::default())?;
    if let Some(old) = ledger
        .iter()
        .find(|v| v.source == c.source && v.reference == c.reference)
    {
        return if old == c {
            Ok(())
        } else {
            Err(Error::KeyConflict)
        };
    }
    if ledger.len() >= 512 {
        return Err(Error::Limit);
    }
    let runs = attempts(tx, p)?;
    if c.run
        .as_ref()
        .is_some_and(|id| !runs.iter().any(|a| &a.run == id))
    {
        return Err(Error::Missing);
    }
    // Fail before writing an invalid correction or an unreportable total.
    ledger.push(c.clone());
    usage::report(a::Interval::default(), runs, ledger).ok_or(Error::Invalid)?;
    let amount = i64::try_from(c.amount_micros.get()).map_err(|_| Error::Invalid)?;
    tx.execute("INSERT INTO charges(project,id,run,source,amount_micros,currency,basis,reconciliation_ref,corrects,original_time)
        VALUES(?1,lower(hex(randomblob(24))),?2,?3,?4,?5,'confirmed',?6,?7,
        (SELECT coalesce(original_time,created_at) FROM charges WHERE project=?1 AND source=?3 AND reconciliation_ref=?7))",
        params![p,c.run.as_ref().map(RunId::as_str),c.source.as_str(),amount,c.currency.as_str(),
            c.reference.as_str(),c.corrects.as_ref().map(|id|id.as_str())])?;
    Ok(())
}

fn decide(
    tx: &Transaction<'_>,
    p: &str,
    task: &TaskId,
    preference: Option<a::Preference>,
) -> Result<a::Decision> {
    let (class,settings):(String,Option<String>)=tx.query_row(
        "SELECT t.class,s.settings FROM tasks t LEFT JOIN route_preferences s ON s.project=t.project AND s.task=t.id
         WHERE t.project=? AND t.id=? AND t.plan IS NOT NULL",params![p,task.as_str()],|r|Ok((r.get(0)?,r.get(1)?)))
        .optional()?.ok_or(Error::Missing)?;
    let pref = match preference {
        Some(x) => x,
        None => settings
            .map(|json| serde_json::from_str(&json))
            .transpose()?
            .unwrap_or_default(),
    };
    let rows = attempts(tx, p)?;
    let receipts = charges(tx, p, &a::Interval::default())?;
    let context = routing::Context {
        fixture_workspace: true,
        busy: rows
            .iter()
            .filter(|r| r.elapsed_seconds.is_none())
            .map(|r| r.profile.clone())
            .collect(),
        limited: rows
            .iter()
            .filter(|r| r.outcome == a::Outcome::Quota)
            .map(|r| r.profile.clone())
            .collect(),
        history: usage::history(&rows, &receipts).ok_or(Error::Integrity)?,
    };
    routing::preview(task.clone(), &class, pref, routing::fixtures(), &context)
        .ok_or(Error::Invalid)
}

pub(super) fn configure(
    tx: &Transaction<'_>,
    p: &str,
    task: &TaskId,
    w: &a::Preference,
) -> Result<()> {
    if read::task(tx, p, task)?.state != TaskState::Queued {
        return Err(Error::Denied);
    }
    decide(tx, p, task, Some(w.clone()))?;
    tx.execute(
        "INSERT INTO route_preferences(project,task,settings,pending) VALUES(?,?,?,1)
        ON CONFLICT(project,task) DO UPDATE SET settings=excluded.settings,pending=pending+1",
        params![p, task.as_str(), serde_json::to_string(w)?],
    )?;
    Ok(())
}

pub(super) fn bind(tx: &Transaction<'_>, p: &str, task: &TaskId, run: &RunId) -> Result<()> {
    let d = decide(tx, p, task, None)?;
    let selected = chosen(&d)?;
    tx.execute(
        "UPDATE runs SET provider=? WHERE project=? AND id=?",
        params![selected.provider, p, run.as_str()],
    )?;
    let eligible: Vec<_> = d.ranked.iter().map(|r| &r.profile.id).collect();
    let scores: Vec<_> = d.ranked.iter().map(|r| &r.scores).collect();
    tx.execute("INSERT INTO routes(project,run,policy_version,eligible,scores,exclusions,decision,decisions)
        VALUES(?1,?2,?3,?4,?5,?6,?7,coalesce((SELECT pending FROM route_preferences WHERE project=?1 AND task=?8),0))",
        params![p,run.as_str(),d.version,serde_json::to_string(&eligible)?,serde_json::to_string(&scores)?,
            serde_json::to_string(&d.excluded)?,serde_json::to_string(&d)?,task.as_str()])?;
    tx.execute(
        "UPDATE route_preferences SET pending=0 WHERE project=? AND task=?",
        params![p, task.as_str()],
    )?;
    Ok(())
}

impl Store {
    pub fn route_preview(
        &self,
        project: &ProjectId,
        task: TaskId,
        preference: Option<a::Preference>,
    ) -> Result<a::Decision> {
        let project = project.clone();
        self.call(move |db| decide(&db.conn.transaction()?, project.as_str(), &task, preference))
    }
    pub fn route_receipt(&self, project: &ProjectId, run: RunId) -> Result<a::Decision> {
        let project = project.clone();
        self.call(move|db|{
            let json:String=db.conn.query_row("SELECT decision FROM routes WHERE project=? AND run=? AND decision IS NOT NULL",
                params![project.as_str(),run.as_str()],|r| r.get(0)).optional()?.ok_or(Error::Missing)?;
            Ok(serde_json::from_str(&json)?)
        })
    }
    pub fn cost_report(&self, project: &ProjectId, period: a::Interval) -> Result<a::Report> {
        let project = project.clone();
        self.call(move |db| {
            let tx = db.conn.transaction()?;
            let p = project.as_str();
            let rows = attempts(&tx, p)?;
            let bills = charges(&tx, p, &period)?;
            usage::report(period, rows, bills).ok_or(Error::Invalid)
        })
    }
}
