use super::*;
use crate::database::{Database, MIGRATIONS};
use branchraft_domain::{
    Authority::{self, *},
    Generation, ProjectId, RunState, Sequence, TaskState,
};
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::Path,
    process::Command,
    sync::Barrier,
};
use tempfile::tempdir;

fn id<T: TryFrom<String, Error = &'static str>>(s: &str) -> T {
    s.to_owned().try_into().unwrap()
}
fn p() -> ProjectId {
    id("p1")
}
fn rev(n: u32) -> Revision {
    Revision::new(n).unwrap()
}
fn project(name: &str) -> Project {
    Project {
        id: id(name),
        common_dir: format!("/fixture/{name}/.git"),
        device: "local".into(),
        baseline_oid: "a".repeat(40),
        integration_ref: "refs/heads/branchraft/integration".into(),
    }
}
fn open(home: &Path) -> Store {
    let store = Store::open(home).unwrap();
    store.register(project("p1")).unwrap();
    store
}
fn apply(s: &Store, authority: Authority, key: &str, change: Change) -> Result<Commit> {
    s.apply(
        &p(),
        &Actor {
            principal: "owner".into(),
            authority,
        },
        &id(key),
        change,
    )
}
fn create(name: &str) -> Change {
    Change::CreateTask {
        task: id(name),
        outcome: "offline test".into(),
    }
}
fn approve() -> Change {
    Change::Transition {
        task: id("t"),
        expected: rev(1),
        next: TaskState::Approved,
    }
}
fn decision(expected: Option<Revision>, content: &str) -> Change {
    Change::ApproveDecision {
        fact: "d".into(),
        scope: "team".into(),
        key: "rounding".into(),
        expected,
        content: content.into(),
        source: "fixture".into(),
        policy_digest: [1; 32],
    }
}
fn queue(s: &Store, name: &str) {
    apply(s, Human, &format!("new-{name}"), create(name)).unwrap();
    apply(
        s,
        Human,
        &format!("approve-{name}"),
        Change::Transition {
            task: id(name),
            expected: rev(1),
            next: TaskState::Approved,
        },
    )
    .unwrap();
    apply(
        s,
        Scheduler,
        &format!("queue-{name}"),
        Change::Transition {
            task: id(name),
            expected: rev(2),
            next: TaskState::Queued,
        },
    )
    .unwrap();
}
fn start(name: &str) -> Change {
    Change::PrepareStart {
        task: id(name),
        expected: rev(3),
        run: id(&format!("run-{name}")),
        agent: id("a"),
        scope: "src/test".into(),
    }
}
fn stop(n: u32) -> Change {
    Change::ConfirmStopped {
        run: id("run-t"),
        generation: Generation::new(n).unwrap(),
        proof: [9; 32],
    }
}

#[test]
fn concurrent_lost_reply_is_one_change_with_one_event() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("data");
    let s = open(&path);
    let barrier = Arc::new(Barrier::new(2));
    let clients = [s.clone(), s.clone()].map(|client| {
        let gate = barrier.clone();
        thread::spawn(move || {
            gate.wait();
            apply(&client, Human, "same", create("t")).unwrap()
        })
    });
    let results = clients.map(|c| c.join().unwrap());
    let original = match results {
        [Commit::Applied(a), Commit::Replayed(b)] | [Commit::Replayed(a), Commit::Applied(b)] => {
            assert_eq!(a, b);
            a
        }
        other => panic!("unexpected commits {other:?}"),
    };
    drop(s);
    let s = open(&path);
    apply(&s, Human, "approve", approve()).unwrap();
    assert_eq!(
        apply(&s, Human, "same", create("t")).unwrap(),
        Commit::Replayed(original.clone())
    );
    assert!(matches!(
        apply(&s, Human, "same", create("t2")),
        Err(Error::KeyConflict)
    ));
    assert!(matches!(apply(&s,Human,"stale",approve()),Err(Error::Stale(r)) if r==rev(2)));
    let first = s.replay(&p(), Sequence::ZERO, 1).unwrap();
    assert_eq!(first.events, [original]);
    assert_eq!(first.head.get(), 2);
    let next = s.replay(&p(), first.events[0].seq, 256).unwrap();
    assert_eq!(next.events.len(), 1);
    assert_eq!(next.events[0].seq, next.head);
    assert_eq!(s.snapshot(&p()).unwrap().cursor, next.head);
    assert!(matches!(
        s.replay(&p(), next.head.next().unwrap(), 1),
        Err(Error::Resync)
    ));
}

#[test]
fn rollback_includes_event_cursor_and_receipt() {
    let dir = tempdir().unwrap();
    let s = open(&dir.path().join("home"));
    s.call(|db| {
        Ok(db.conn.execute_batch(
            "CREATE TEMP TRIGGER fail_insert BEFORE INSERT ON operations
        BEGIN SELECT RAISE(ABORT,'fixture fault'); END;",
        )?)
    })
    .unwrap();
    assert!(matches!(
        apply(&s, Human, "write", create("t")),
        Err(Error::Sql(_))
    ));
    let snap = s.snapshot(&p()).unwrap();
    assert!(snap.tasks.is_empty());
    assert_eq!(snap.cursor, Sequence::ZERO);
    s.call(|db| Ok(db.conn.execute_batch("DROP TRIGGER fail_insert")?))
        .unwrap();
    assert!(matches!(
        apply(&s, Human, "write", create("t")),
        Ok(Commit::Applied(_))
    ));
    assert_eq!(
        s.replay(&p(), Sequence::ZERO, 1).unwrap().events[0]
            .seq
            .get(),
        1
    );
}

#[test]
fn project_principal_and_authority_boundaries() {
    let dir = tempdir().unwrap();
    let s = open(&dir.path().join("home"));
    s.register(project("p2")).unwrap();
    assert!(matches!(
        s.register(Project {
            id: id("alias"),
            ..project("p1")
        }),
        Err(Error::KeyConflict)
    ));
    apply(&s, Human, "write", create("t")).unwrap();
    for (name, user) in [("p2", "owner"), ("p1", "other")] {
        s.apply(
            &id(name),
            &Actor {
                principal: user.into(),
                authority: Human,
            },
            &id("write"),
            create("t2"),
        )
        .unwrap();
    }
    assert_eq!(s.snapshot(&id("p2")).unwrap().tasks.len(), 1);
    assert_eq!(s.snapshot(&p()).unwrap().tasks.len(), 2);
    assert!(matches!(
        apply(&s, Agent, "approve", approve()),
        Err(Error::Denied)
    ));
    assert!(matches!(
        apply(&s, Agent, "decide", decision(None, "up")),
        Err(Error::Denied)
    ));
    apply(&s, Human, "decide", decision(None, "up")).unwrap();
    apply(&s, Human, "replace", decision(Some(rev(1)), "down")).unwrap();
    assert!(matches!(
        apply(&s, Human, "old", decision(Some(rev(1)), "up")),
        Err(Error::Stale(_))
    ));
    assert_eq!(s.snapshot(&p()).unwrap().decisions[0].content, "down");
    s.call(|db| {
        assert!(
            db.conn
                .execute(
                    "UPDATE fact_revisions SET content='change' WHERE revision=1",
                    []
                )
                .is_err()
        );
        assert!(
            db.conn
                .execute(
                    "INSERT INTO task_edges(project,task,needs) VALUES('p2','t2','t')",
                    []
                )
                .is_err()
        );
        assert!(
            db.conn
                .execute(
                    "INSERT INTO task_edges(project,task,needs) VALUES('p1','t','t')",
                    []
                )
                .is_err()
        );
        Ok(())
    })
    .unwrap();
}

fn previous(home: &Path) -> Store {
    let s = Store::start(Database::open_at(home, None, &MIGRATIONS[..1]).unwrap()).unwrap();
    s.register(project("p1")).unwrap();
    apply(&s, Human, "policy", decision(None, "half-even")).unwrap();
    s
}

#[test]
fn migration_failure_rolls_back_and_preserves_verified_backup() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("old");
    let s = previous(&path);
    let expected = s.snapshot(&p()).unwrap();
    drop(s);
    let broken = [
        MIGRATIONS[0],
        "CREATE TABLE partially_updated (id TEXT); INVALID SQL",
    ];
    assert!(Database::open_at(&path, None, &broken).is_err());
    let conn = rusqlite::Connection::open(path.join("state.sqlite3")).unwrap();
    assert_eq!(
        conn.pragma_query_value(None, "user_version", |r| r.get::<_, i32>(0))
            .unwrap(),
        1
    );
    assert!(conn.prepare("SELECT * FROM partially_updated").is_err());
    drop(conn);
    let backup = path.join("backup-v1-1.sqlite3");
    let restored = Store::restore(&backup, dir.path().join("restored")).unwrap();
    assert_eq!(restored.snapshot(&p()).unwrap(), expected);
    assert!(Store::restore(&backup, &path).is_err());
    assert_eq!(open(&path).snapshot(&p()).unwrap(), expected);
    assert!(path.join("backup-v1-2.sqlite3").exists());
}

#[test]
fn restart_after_intent_and_restore_do_not_dispatch_again() {
    // A separate copy of this test exits without destructors after the commit.
    // The parent must recover the WAL with no cooperation from the old worker.
    if std::env::var_os("BRANCHRAFT_CRASH_TEST").is_some() {
        let s = Store::open("old").unwrap();
        assert!(matches!(
            apply(&s, Scheduler, "start", start("t")),
            Ok(Commit::Applied(_))
        ));
        std::process::exit(73);
    }
    let dir = tempdir().unwrap();
    let path = dir.path().join("old");
    let s = previous(&path);
    queue(&s, "t");
    queue(&s, "other");
    drop(s);
    let status = Command::new(std::env::current_exe().unwrap())
        .env_clear()
        .env("BRANCHRAFT_CRASH_TEST", "1")
        .current_dir(dir.path())
        .args([
            "--exact",
            "tests::restart_after_intent_and_restore_do_not_dispatch_again",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(73));
    assert!(path.join("backup-v1-1.sqlite3").is_file());
    let s = open(&path);
    let snap = s.snapshot(&p()).unwrap();
    assert_eq!(snap.decisions[0].content, "half-even");
    assert_eq!(snap.jobs.len(), 1);
    assert_eq!(snap.jobs[0].state, RunState::Interrupted);
    assert!(!snap.jobs[0].released && snap.needs_recovery);
    assert_eq!(snap.cursor.get(), 9);
    let backup = s.backup().unwrap();
    drop(s);
    let s = Store::restore(backup, dir.path().join("fresh")).unwrap();
    assert_eq!(s.snapshot(&p()).unwrap(), snap);
    assert!(matches!(
        apply(&s, Scheduler, "start", start("t")),
        Ok(Commit::Replayed(_))
    ));
    assert!(matches!(
        apply(&s, Scheduler, "another", start("other")),
        Err(Error::Recovery)
    ));
    assert!(matches!(
        apply(&s, Runtime, "bad", stop(2)),
        Err(Error::Denied)
    ));
    assert!(matches!(
        apply(&s, Agent, "wrong", stop(1)),
        Err(Error::Denied)
    ));
    assert_eq!(s.snapshot(&p()).unwrap(), snap);
    apply(&s, Runtime, "release", stop(1)).unwrap();
    assert!(matches!(
        apply(&s, Runtime, "release", stop(1)),
        Ok(Commit::Replayed(_))
    ));
    let recovered = s.snapshot(&p()).unwrap();
    assert!(recovered.jobs[0].released && !recovered.needs_recovery);
    assert_eq!(recovered.cursor.get(), 10);
    apply(&s, Scheduler, "another", start("other")).unwrap();
}

#[test]
fn acknowledged_start_still_holds_its_claim_until_stopped() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("home");
    let s = open(&path);
    queue(&s, "t");
    queue(&s, "other");
    apply(&s, Scheduler, "start", start("t")).unwrap();
    let ack = Change::Started {
        run: id("run-t"),
        generation: Generation::FIRST,
    };
    apply(&s, Runtime, "ack", ack.clone()).unwrap();
    assert!(matches!(
        apply(&s, Runtime, "ack", ack),
        Ok(Commit::Replayed(_))
    ));
    assert!(matches!(
        apply(&s, Scheduler, "more", start("other")),
        Err(Error::ScopeBusy)
    ));
    let active = s.snapshot(&p()).unwrap();
    assert_eq!(active.jobs[0].state, RunState::Running);
    assert_eq!(active.tasks[0].state, TaskState::Queued);
    drop(s);
    let s = open(&path);
    assert!(s.snapshot(&p()).unwrap().needs_recovery);
    apply(&s, Runtime, "stopped", stop(1)).unwrap();
    drop(s);
    assert!(!open(&path).snapshot(&p()).unwrap().needs_recovery);
}

#[test]
fn refuse_newer_history_drift_and_corrupt_restore() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("home");
    let backup = open(&path).backup().unwrap();
    let db = path.join("state.sqlite3");
    rusqlite::Connection::open(&db)
        .unwrap()
        .execute_batch("PRAGMA user_version=999")
        .unwrap();
    assert!(matches!(Store::open(&path), Err(Error::Version(999))));
    rusqlite::Connection::open(&db)
        .unwrap()
        .execute_batch("PRAGMA user_version=2;UPDATE migrations SET checksum=zeroblob(32)")
        .unwrap();
    assert!(matches!(Store::open(&path), Err(Error::Integrity)));
    fs::write(&backup, b"invalid").unwrap();
    assert!(Store::restore(backup, dir.path().join("fresh")).is_err());
}

#[test]
fn private_single_owner_and_symlink_checks() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("home");
    let s = open(&path);
    assert!(matches!(Store::open(&path), Err(Error::Locked)));
    let alias = dir.path().join("alias");
    symlink(&path, &alias).unwrap();
    assert!(matches!(Store::open(alias), Err(Error::Permissions)));
    let backup = s.backup().unwrap();
    for file in [
        path.join("state.sqlite3"),
        backup,
        path.join("state.sqlite3-wal"),
    ] {
        assert_eq!(file.metadata().unwrap().permissions().mode() & 0o077, 0);
    }
    drop(s);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(Store::open(&path), Err(Error::Permissions)));
}
