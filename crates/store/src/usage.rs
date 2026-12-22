//! Observations are append-only and idempotent. The original session baseline
//! and exact raw counters are retained, never a rounded dollar amount or chat.
use crate::{Error, Result, Store, read};
use branchraft_domain::{
    Generation, ProjectId, RunId, RunState,
    meter::{self, Basis, Reading, Source, Usage},
};
use rusqlite::{Connection, params};

#[derive(Debug, PartialEq, Eq)]
pub struct ObservedUsage {
    pub source: Option<Source>,
    pub records: u16,
    pub allocation: Reading,
    pub incomplete: bool,
}

fn load(conn: &Connection, p: &str, run: &RunId, g: Generation) -> Result<(Vec<Usage>, RunState)> {
    let job = read::job(conn, p, run)?;
    if job.generation != g {
        return Err(Error::Invalid);
    }
    let mut stmt = conn.prepare(
        "SELECT measurement FROM usage_events
        WHERE project=? AND run=? ORDER BY rowid LIMIT 257",
    )?;
    let mut samples = vec![];
    for row in stmt.query_map(params![p, run.as_str()], |r| r.get::<_, Option<String>>(0))? {
        let raw = row?.ok_or(Error::Integrity)?;
        samples.push(serde_json::from_str(&raw)?);
    }
    if samples.len() > 256 {
        return Err(Error::Limit);
    }
    Ok((samples, job.state))
}

impl Store {
    /// Trusted daemon callback. Retry the entire observed prefix after an
    /// interrupted write. A conflicting ID or counter rollback aborts the batch.
    pub fn ingest_usage(
        &self,
        project: &ProjectId,
        run: &RunId,
        g: Generation,
        incoming: Vec<Usage>,
    ) -> Result<()> {
        if incoming.len() > 256 {
            return Err(Error::Limit);
        }
        let p = project.as_str().to_owned();
        let run = run.clone();
        self.call(move|db|{
            let tx=db.conn.transaction()?;
            let (mut samples,state)=load(&tx,&p,&run,g)?;
            for u in incoming{
                if let Some(old)=samples.iter().find(|old| old.id==u.id && old.source==u.source){
                    if old!=&u{return Err(Error::KeyConflict);}
                    continue;
                }
                if !matches!(state,RunState::Starting|RunState::Running|RunState::Waiting|RunState::Stopping){return Err(Error::Denied);}
                if samples.len()==256{return Err(Error::Limit);}
                let t=u.reading.tokens;
                if !u.reading.valid(){return Err(Error::Invalid);}
                let basis=match u.basis{Basis::Delta=>"delta",Basis::Cumulative{..}=>"cumulative"};
                tx.execute("INSERT INTO usage_events(project,run,source,event_key,input_tokens,output_tokens,cached_tokens,basis,measurement)
                    VALUES(?,?,?,?,?,?,?,?,?)",params![p,run.as_str(),u.source.label(),u.id.as_str(),t.map(|n|n.input as i64),
                    t.map(|n|n.output as i64),t.map(|n|n.cached as i64),basis,serde_json::to_string(&u)?])?;
                samples.push(u);
            }
            meter::allocation(&samples).ok_or(Error::Invalid)?;
            tx.commit()?;
            Ok(())
        })
    }

    pub fn observed_usage(
        &self,
        project: &ProjectId,
        run: &RunId,
        g: Generation,
    ) -> Result<ObservedUsage> {
        let (p, run) = (project.as_str().to_owned(), run.clone());
        self.call(move |db| {
            let (samples, state) = load(&db.conn, &p, &run, g)?;
            let allocation = meter::allocation(&samples).ok_or(Error::Integrity)?;
            Ok(ObservedUsage {
                source: samples.first().map(|s| s.source),
                records: samples.len() as u16,
                allocation,
                incomplete: allocation.tokens.is_none()
                    || !matches!(state, RunState::Exited | RunState::Frozen),
            })
        })
    }
}
