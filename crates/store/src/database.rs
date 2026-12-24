use crate::{Error, Result};
use rusqlite::{
    Connection, OpenFlags,
    backup::{Backup, StepResult},
    params,
};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, ErrorKind},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::Duration,
};

pub(super) const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/001_core.sql"),
    include_str!("../migrations/002_evidence.sql"),
    include_str!("../migrations/003_cache_presence.sql"),
    include_str!("../migrations/004_fixture_exit.sql"),
    include_str!("../migrations/005_fixture_guard.sql"),
    include_str!("../migrations/006_fixture_output.sql"),
    include_str!("../migrations/007_worktree_ownership.sql"),
    include_str!("../migrations/008_plans.sql"),
    include_str!("../migrations/009_measurements.sql"),
    include_str!("../migrations/010_memory.sql"),
    include_str!("../migrations/011_routing.sql"),
    include_str!("../migrations/012_delivery.sql"),
];

// Database drops fields in declaration order. Close SQLite first, then
// explicitly release the lock. A concurrent fork can briefly retain another
// descriptor for the same open file description until close-on-exec.
struct WriterLock(File);
impl Drop for WriterLock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

pub(super) struct Database {
    pub conn: Connection,
    pub home: PathBuf,
    _lock: WriterLock,
}

pub(super) fn private(path: &Path, directory: bool) -> Result<()> {
    let m = path.symlink_metadata()?;
    let kind_ok = if directory {
        m.is_dir()
    } else {
        m.is_file() && m.nlink() == 1
    };
    if !kind_ok || m.uid() != rustix::process::getuid().as_raw() || m.mode() & 0o077 != 0 {
        return Err(Error::Permissions);
    }
    Ok(())
}

pub(super) fn create(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

fn reserve(path: &Path) -> Result<File> {
    match create(path) {
        Ok(file) => Ok(file),
        Err(err) if err.kind() == ErrorKind::AlreadyExists => {
            private(path, false)?;
            Ok(OpenOptions::new()
                .write(true)
                .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
                .open(path)?)
        }
        Err(err) => Err(err.into()),
    }
}

fn connect(path: &Path, mode: OpenFlags) -> Result<Connection> {
    private(path, false)?;
    for suffix in ["-wal", "-shm", "-journal"] {
        match private(
            &{
                let mut name = path.as_os_str().to_owned();
                name.push(suffix);
                PathBuf::from(name)
            },
            false,
        ) {
            Err(Error::Io(err)) if err.kind() == ErrorKind::NotFound => {}
            result => result?,
        }
    }
    let conn = Connection::open_with_flags(path, mode | OpenFlags::SQLITE_OPEN_NOFOLLOW)?;
    conn.busy_timeout(Duration::from_secs(2))?;
    conn.execute_batch(
        "PRAGMA foreign_keys=ON; PRAGMA trusted_schema=OFF; PRAGMA synchronous=FULL;",
    )?;
    Ok(conn)
}

impl Database {
    pub(super) fn open(home: &Path, restore: Option<&Path>) -> Result<Self> {
        Self::open_at(home, restore, MIGRATIONS)
    }

    pub(super) fn open_at(home: &Path, restore: Option<&Path>, scripts: &[&str]) -> Result<Self> {
        let source = if let Some(source) = restore {
            private(source, false)?;
            let src = connect(&source.canonicalize()?, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
            if validate(&src, MIGRATIONS)? == 0 {
                return Err(Error::Integrity);
            }
            Some(src)
        } else {
            None
        };
        match fs::DirBuilder::new().mode(0o700).create(home) {
            Err(e) if restore.is_none() && e.kind() == ErrorKind::AlreadyExists => {}
            result => result?,
        }
        private(home, true)?;
        let home = home.canonicalize()?;
        let lock = reserve(&home.join("writer.lock"))?;
        lock.try_lock().map_err(|err| match err {
            fs::TryLockError::WouldBlock => Error::Locked,
            fs::TryLockError::Error(err) => err.into(),
        })?;
        let lock = WriterLock(lock);
        let path = home.join("state.sqlite3");
        if let Some(src) = source {
            copy(&src, &path)?;
        } else {
            reserve(&path)?;
        }
        let conn = connect(&path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        let mut db = Self {
            conn,
            home,
            _lock: lock,
        };
        db.upgrade(scripts)?;
        let journal: String = db
            .conn
            .query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))?;
        if journal != "wal" {
            return Err(Error::Integrity);
        }
        Ok(db)
    }

    fn upgrade(&mut self, scripts: &[&str]) -> Result<()> {
        let version = validate(&self.conn, scripts)?;
        if version == scripts.len() {
            return Ok(());
        }
        if version > 0 {
            self.backup()?;
        }
        migrate(&mut self.conn, version, scripts)
    }

    pub(super) fn backup(&self) -> Result<PathBuf> {
        let version = validate(&self.conn, MIGRATIONS)?;
        if version == 0 {
            return Err(Error::Integrity);
        }
        for n in 1..=99999 {
            let path = self.home.join(format!("backup-v{version}-{n}.sqlite3"));
            match copy(&self.conn, &path) {
                Err(Error::Io(err)) if err.kind() == ErrorKind::AlreadyExists => continue,
                result => {
                    result?;
                    return Ok(path);
                }
            }
        }
        Err(Error::Limit)
    }
}

fn copy(src: &Connection, path: &Path) -> Result<()> {
    let parent = path.parent().ok_or(Error::Invalid)?;
    let stats = rustix::fs::statvfs(parent).map_err(io::Error::from)?;
    let bytes: i64 = src.query_row(
        "SELECT page_count*page_size FROM pragma_page_count,pragma_page_size",
        [],
        |r| r.get(0),
    )?;
    if stats.f_bavail.saturating_mul(stats.f_frsize)
        < (bytes as u64).saturating_mul(2).saturating_add(1024 * 1024)
    {
        return Err(Error::Space);
    }
    let file = create(path)?;
    let mut dst = connect(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    if !matches!(Backup::new(src, &mut dst)?.step(-1)?, StepResult::Done) {
        return Err(Error::Busy);
    }
    let journal: String = dst.query_row("PRAGMA journal_mode=DELETE", [], |r| r.get(0))?;
    if journal != "delete" || validate(&dst, MIGRATIONS)? == 0 {
        return Err(Error::Integrity);
    }
    drop(dst);
    file.sync_all()?;
    File::open(parent)?.sync_all()?;
    Ok(())
}

fn validate(conn: &Connection, scripts: &[&str]) -> Result<usize> {
    let v: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if !(0..=scripts.len() as i64).contains(&v) {
        return Err(Error::Version(v));
    }
    let ok: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    if ok != "ok" || conn.prepare("PRAGMA foreign_key_check")?.exists([])? {
        return Err(Error::Integrity);
    }
    if v == 0 {
        if conn.prepare("SELECT 1 FROM sqlite_schema")?.exists([])? {
            return Err(Error::Integrity);
        }
    } else {
        let mut history =
            conn.prepare("SELECT version,checksum FROM migrations ORDER BY version")?;
        let mut rows = history.query([])?;
        for (i, sql) in scripts.iter().take(v as usize).enumerate() {
            let row = rows.next()?.ok_or(Error::Integrity)?;
            if row.get::<_, i64>(0)? != i as i64 + 1
                || row.get::<_, Vec<u8>>(1)? != Sha256::digest(sql).as_slice()
            {
                return Err(Error::Integrity);
            }
        }
        if rows.next()?.is_some() {
            return Err(Error::Integrity);
        }
    }
    Ok(v as usize)
}

pub(super) fn migrate(conn: &mut Connection, from: usize, scripts: &[&str]) -> Result<()> {
    // Rebuilding the runs table requires a temporary suspension outside the
    // transaction. Validate all references before commit and re-enable even
    // on a failed migration. No other writer can access the connection here.
    conn.pragma_update(None, "foreign_keys", false)?;
    let result = (|| {
        let tx = conn.transaction()?;
        for (i, sql) in scripts.iter().enumerate().skip(from) {
            tx.execute_batch(sql)?;
            tx.execute(
                "INSERT INTO migrations(version,checksum) VALUES(?1,?2)",
                params![i as i64 + 1, Sha256::digest(sql).as_slice()],
            )?;
            tx.pragma_update(None, "user_version", i as i64 + 1)?;
        }
        validate(&tx, scripts)?;
        tx.commit()?;
        Ok(())
    })();
    conn.pragma_update(None, "foreign_keys", true)?;
    result
}

#[test]
fn shutdown_releases_writer_even_if_a_descriptor_was_duplicated() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("restart");
    let db = Database::open(&home, None).unwrap();
    // Model the open file description held briefly by a parallel child before exec.
    let duplicate = db._lock.0.try_clone().unwrap();
    assert!(matches!(Database::open(&home, None), Err(Error::Locked)));
    drop(db);
    let next = Database::open(&home, None).unwrap();
    drop(duplicate);
    assert!(matches!(Database::open(&home, None), Err(Error::Locked)));
    drop(next);
}
