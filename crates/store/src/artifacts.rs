//! Private, disposable cache. Only opaque identifiers cross this boundary.
//! File operations run outside transactions and never follow a stored path.
use crate::{
    Error, Event, Result, Store,
    database::{Database, create, private},
    journal::{append, identifier},
    read::revision,
};
use branchraft_domain::{CandidateId, ProjectId};
use rusqlite::{OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

const BUDGET: i64 = 100 * 1024 * 1024;
const WEEK: i64 = 7 * 86400;
const REPLAY_WINDOW: i64 = 30 * 86400;

pub struct Artifact {
    pub id: String,
    pub owner: String,
    pub protected: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Retention {
    pub artifacts: usize,
    pub events: usize,
}

fn name(p: &str, id: &str) -> String {
    use std::fmt::Write;
    let mut path = String::from("cache-");
    for byte in Sha256::digest(format!("{p}/{id}")) {
        write!(path, "{byte:02x}").expect("writing to a string");
    }
    path.push_str(".bin");
    path
}

fn verified(path: &Path, size: i64, digest: &[u8]) -> Result<Vec<u8>> {
    private(path, false)?;
    if !(0..=BUDGET).contains(&size) {
        return Err(Error::Integrity);
    }
    let mut bytes = Vec::new();
    fs::OpenOptions::new()
        .read(true)
        .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
        .open(path)?
        .take(size as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as i64 != size || Sha256::digest(&bytes).as_slice() != digest {
        return Err(Error::Integrity);
    }
    Ok(bytes)
}

impl Store {
    /// Cache a sanitized body. Unresolved material must be pinned at insertion.
    /// An over-budget write fails before any existing evidence is displaced.
    pub fn put_artifact(
        &self,
        project: &ProjectId,
        artifact: Artifact,
        body: Vec<u8>,
    ) -> Result<()> {
        identifier(&artifact.id)?;
        identifier(&artifact.owner)?;
        let p = project.as_str().to_owned();
        let size = body.len() as i64;
        if size > BUDGET {
            return Err(Error::Limit);
        }
        let digest = Sha256::digest(&body);
        self.call(move |db| {
            let Artifact { id, owner, protected } = artifact;
            let filename = name(&p, &id);
            let path = db.home.join(&filename);
            let args = params![p, id, owner, filename, digest.as_slice(), size, protected];
            if db
                .conn
                .prepare(
                    "SELECT 1 FROM artifacts WHERE project=?1 AND id=?2 AND owner=?3 AND path=?4
                AND digest=?5 AND size=?6 AND protected=?7 AND deleting=0 AND present=1",
                )?
                .exists(args)?
            {
                verified(&path, size, digest.as_slice())?;
                return Ok(());
            }
            let used: i64 = db
                .conn
                .query_row("SELECT coalesce(sum(size),0) FROM artifacts WHERE project=? AND present=1", [&p], |r| r.get(0))?;
            if used > BUDGET - size {
                return Err(Error::Limit);
            }
            if !db.conn.prepare("SELECT 1 FROM projects WHERE id=?")?.exists([&p])? {
                return Err(Error::Missing);
            }
            if db.conn.prepare("SELECT 1 FROM artifacts WHERE project=? AND id=?")?.exists(params![p, id])? {
                return Err(Error::KeyConflict);
            }
            // Reserve before writing. A crash leaves a hidden row for the next sweep.
            if path.try_exists()? {
                return Err(Error::KeyConflict);
            }
            db.conn.execute(
                "INSERT INTO artifacts(project,id,owner,path,digest,size,protected,expires_at,deleting)
                VALUES(?1,?2,?3,?4,?5,?6,?7,unixepoch()+?8,1)",
                params![p, id, owner, filename, digest.as_slice(), size, protected, WEEK],
            )?;
            let mut file = create(&path)?;
            file.write_all(&body)?;
            file.sync_all()?;
            db.conn.execute("UPDATE artifacts SET deleting=0 WHERE project=? AND id=?", params![p, id])?;
            Ok(())
        })
    }

    pub fn artifact(&self, project: &ProjectId, id: &str) -> Result<Vec<u8>> {
        identifier(id)?;
        let (p, id) = (project.as_str().to_owned(), id.to_owned());
        self.call(move |db| {
            let (size, digest) = db
                .conn
                .query_row(
                    "SELECT size,digest FROM artifacts WHERE project=? AND id=? AND deleting=0 AND present=1",
                    params![p, id],
                    |r| Ok((r.get(0)?, r.get::<_, Vec<u8>>(1)?)),
                )
                .optional()?
                .ok_or(Error::Missing)?;
            let body = verified(&db.home.join(name(&p, &id)), size, &digest);
            if let Err(error) = &body {
                let missing = matches!(error,Error::Io(e) if e.kind()==io::ErrorKind::NotFound);
                invalidate(db, &p, &id, missing)?
            }
            body
        })
    }

    /// A maintenance tick. Drop only a contiguous old prefix even if wall time
    /// moves backwards. Idempotency receipts are independent of this window.
    pub fn expire(&self, project: &ProjectId) -> Result<Retention> {
        let p = project.as_str().to_owned();
        self.call(move |db| {
            let tx = db.conn.transaction()?;
            let now: i64 = tx.query_row("SELECT unixepoch()", [], |r| r.get(0))?;
            let found = tx.execute(
                "UPDATE projects SET floor=max(floor,coalesce(
                (SELECT min(seq)-1 FROM events WHERE project=?1 AND created_at>?2),cursor)) WHERE id=?1",
                params![p, now - REPLAY_WINDOW],
            )?;
            if found != 1 {
                return Err(Error::Missing);
            }
            let events = tx.execute("DELETE FROM events WHERE project=?1 AND seq<=(SELECT floor FROM projects WHERE id=?1)", [&p])?;
            tx.execute("UPDATE messages SET body=NULL WHERE project=? AND expires_at<=?", params![p, now])?;
            tx.execute(
                "UPDATE artifacts SET deleting=1 WHERE project=?1 AND protected=0 AND expires_at<=?2
                AND NOT EXISTS(SELECT 1 FROM checks WHERE project=?1 AND artifact=artifacts.id)
                AND NOT EXISTS(SELECT 1 FROM messages WHERE project=?1 AND body=artifacts.id)",
                params![p, now],
            )?;
            tx.commit()?;
            let files = db
                .conn
                .prepare("SELECT id,size,digest FROM artifacts WHERE project=? AND deleting=1")?
                .query_map([&p], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, Vec<u8>>(2)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let mut artifacts = 0;
            for (id, size, digest) in files {
                let path = db.home.join(name(&p, &id));
                match verified(&path, size, &digest) {
                    Ok(_) => fs::remove_file(path)?,
                    Err(Error::Io(err)) if err.kind() == io::ErrorKind::NotFound => {}
                    Err(e) => return Err(e),
                }
                artifacts += db.conn.execute("DELETE FROM artifacts WHERE project=? AND id=? AND deleting=1", params![p, id])?;
            }
            Ok(Retention { events, artifacts })
        })
    }
}

/// A restored database lacks the cache. Also check retained proofs on ordinary
/// startup. No candidate relying on a missing or corrupt proof stays eligible.
pub(super) fn reconcile(db: &mut Database) -> Result<()> {
    if db
        .conn
        .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))?
        < 3
    {
        return Ok(());
    }
    let inventory = db
        .conn
        .prepare(
            "SELECT a.project,a.id,a.size,a.digest,EXISTS(
            SELECT 1 FROM checks c WHERE a.project=c.project AND a.id=c.artifact AND c.status='passed')
         FROM artifacts a WHERE a.present=1 AND a.deleting=0",
        )?
        .query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get(2)?, r.get::<_, Vec<u8>>(3)?, r.get::<_, bool>(4)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (p, id, size, digest, required) in inventory {
        let path = db.home.join(name(&p, &id));
        let missing = match path.symlink_metadata() {
            Ok(_) => false,
            Err(e) if e.kind() == io::ErrorKind::NotFound => true,
            Err(e) => return Err(e.into()),
        };
        if missing || (required && verified(&path, size, &digest).is_err()) {
            invalidate(db, &p, &id, missing)?;
        }
    }
    Ok(())
}

fn invalidate(db: &mut Database, p: &str, id: &str, missing: bool) -> Result<()> {
    let tx = db.conn.transaction()?;
    if missing {
        tx.execute(
            "UPDATE artifacts SET present=0 WHERE project=? AND id=?",
            params![p, id],
        )?;
    }
    let stale = tx
        .prepare(
            "UPDATE candidates SET state='stale',revision=revision+1,updated_at=unixepoch()
        WHERE project=?1 AND state IN ('building','checking','eligible','approved') AND id IN (
          SELECT candidate FROM checks WHERE project=?1 AND artifact=?2
          UNION SELECT i.candidate FROM candidate_runs i JOIN checks c ON i.project=c.project AND i.run=c.run
          WHERE i.project=?1 AND c.artifact=?2)
        RETURNING id,revision",
        )?
        .query_map(params![p, id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (candidate, rev) in stale {
        let candidate = CandidateId::try_from(candidate).map_err(|_| Error::Integrity)?;
        append(&tx, p, revision(rev)?, Event::EvidenceMissing { candidate })?;
    }
    tx.execute("UPDATE checks SET status='inconclusive' WHERE project=? AND artifact=? AND status='passed'", params![p, id])?;
    tx.commit()?;
    Ok(())
}
