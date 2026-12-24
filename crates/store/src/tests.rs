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
        .execute_batch("PRAGMA user_version=3;UPDATE migrations SET checksum=zeroblob(32)")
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
fn put(s: &Store, name: &str, protected: bool) -> Result<()> {
    s.put_artifact(
        &p(),
        Artifact {
            id: name.into(),
            owner: "owner".into(),
            protected,
        },
        b"sanitized".to_vec(),
    )
}

#[test]
fn expiry_trims_only_a_prefix_and_leaves_receipts() {
    let dir = tempdir().unwrap();
    let (s, project) = fixture::open(dir.path().join("store")).unwrap();
    assert_eq!(project, p());
    for task in ["t1", "t2", "t3"] {
        apply(&s, Human, task, create(task)).unwrap();
    }
    // Simulate a clock adjustment that put the third event before the second.
    s.call(|db| {
        Ok(db
            .conn
            .execute_batch("UPDATE events SET created_at=unixepoch()-31*86400 WHERE seq!=2")?)
    })
    .unwrap();
    assert_eq!(s.expire(&p()).unwrap().events, 1);
    assert!(matches!(
        s.replay(&p(), Sequence::ZERO, 5),
        Err(Error::Resync)
    ));
    assert_eq!(
        s.replay(&p(), Sequence::ZERO.next().unwrap(), 5)
            .unwrap()
            .events
            .len(),
        2
    );
    let snap = s.snapshot(&p()).unwrap();
    assert_eq!(snap.tasks.len(), 3);
    s.call(|db| Ok(db.conn.execute_batch("UPDATE events SET created_at=0")?))
        .unwrap();
    assert_eq!(s.expire(&p()).unwrap().events, 2);
    assert!(matches!(
        apply(&s, Human, "t1", create("t1")),
        Ok(Commit::Replayed(_))
    ));
    apply(&s, Human, "new", create("t4")).unwrap();
    let page = s.replay(&p(), snap.cursor, 5).unwrap();
    assert_eq!(page.events[0].seq.get(), 4);
    assert_eq!(page.events.len(), 1);
    s.call(|db| Ok(db.conn.execute_batch("DELETE FROM events WHERE seq=4")?))
        .unwrap();
    assert!(matches!(s.replay(&p(), snap.cursor, 1), Err(Error::Resync)));
}

#[test]
fn cleanup_is_project_scoped_and_does_not_evict_protected_evidence() {
    let dir = tempdir().unwrap();
    let s = open(&dir.path().join("home"));
    put(&s, "old", false).unwrap();
    put(&s, "old", false).unwrap();
    put(&s, "needed", true).unwrap();
    assert!(matches!(put(&s, "../outside", false), Err(Error::Invalid)));
    assert_eq!(
        s.expire(&p()).unwrap(),
        Retention {
            events: 0,
            artifacts: 0
        }
    );
    s.register(project("p2")).unwrap();
    s.put_artifact(
        &id("p2"),
        Artifact {
            id: "old".into(),
            owner: "owner".into(),
            protected: false,
        },
        b"second".to_vec(),
    )
    .unwrap();
    s.call(|db| {
        let ttl: i64 = db.conn.query_row(
            "SELECT expires_at-created_at FROM artifacts LIMIT 1",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(ttl, 7 * 86400);
        Ok(db.conn.execute_batch("UPDATE artifacts SET expires_at=0")?)
    })
    .unwrap();
    assert_eq!(s.expire(&p()).unwrap().artifacts, 1);
    assert!(matches!(s.artifact(&p(), "old"), Err(Error::Missing)));
    assert_eq!(s.artifact(&p(), "needed").unwrap(), b"sanitized");
    assert_eq!(s.artifact(&id("p2"), "old").unwrap(), b"second");
    s.call(|db| {
        Ok(db
            .conn
            .execute_batch("UPDATE artifacts SET size=104857600 WHERE id='needed'")?)
    })
    .unwrap();
    assert!(matches!(put(&s, "overflow", false), Err(Error::Limit)));
}

#[test]
fn cleanup_rejects_a_substituted_file_and_resumes_after_unlink() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("home");
    let s = open(&path);
    put(&s, "old", false).unwrap();
    let target = dir.path().join("user.txt");
    fs::write(&target, "keep").unwrap();
    let name = s
        .call(|db| {
            db.conn.execute_batch("UPDATE artifacts SET expires_at=0")?;
            Ok(db
                .conn
                .query_row("SELECT path FROM artifacts", [], |r| r.get::<_, String>(0))?)
        })
        .unwrap();
    let body = path.join(name);
    fs::remove_file(&body).unwrap();
    symlink(&target, &body).unwrap();
    assert!(matches!(s.expire(&p()), Err(Error::Permissions)));
    assert_eq!(fs::read_to_string(&target).unwrap(), "keep");
    fs::remove_file(&body).unwrap();
    drop(s);
    assert_eq!(open(&path).expire(&p()).unwrap().artifacts, 1);
}

#[test]
fn restore_invalidates_a_candidate_whose_proof_file_is_missing() {
    let dir = tempdir().unwrap();
    let s = open(&dir.path().join("source"));
    put(&s, "proof", false).unwrap();
    s.call(|db| {
        Ok(db.conn.execute_batch(
            "
        INSERT INTO candidates(project,id,head_oid,candidate_oid,check_digest,policy_digest,manifest_digest,state)
            VALUES('p1','c1','base','candidate','checks','policy','manifest','approved');
        INSERT INTO checks(project,id,candidate,command_id,input_digest,status,duration_ms,artifact)
            VALUES('p1','check','c1','fixture','input','passed',5,'proof');
        UPDATE artifacts SET expires_at=0;
    ",
        )?)
    })
    .unwrap();
    assert_eq!(s.expire(&p()).unwrap().artifacts, 0);
    let restored = Store::restore(s.backup().unwrap(), dir.path().join("restored")).unwrap();
    let events = restored.replay(&p(), Sequence::ZERO, 10).unwrap().events;
    assert_eq!(events.len(), 1);
    assert_eq!(
        events[0].event,
        Event::EvidenceMissing {
            candidate: id("c1")
        }
    );
    restored
        .call(|db| {
            assert!(
                db.conn
                    .prepare("SELECT 1 FROM candidates WHERE state='stale'")?
                    .exists([])?
            );
            assert!(
                db.conn
                    .prepare("SELECT 1 FROM checks WHERE status='inconclusive'")?
                    .exists([])?
            );
            Ok(())
        })
        .unwrap();
    assert_eq!(s.artifact(&p(), "proof").unwrap(), b"sanitized");
}

#[test]
fn competing_starts_grant_one_dispatch_and_one_active_agent_slot() {
    let dir = tempdir().unwrap();
    let (s, project) = fixture::open(dir.path().join("db")).unwrap();
    queue(&s, "t");
    queue(&s, "other");
    let gate = Arc::new(Barrier::new(2));
    let clients = [s.clone(), s.clone()].map(|client| {
        let gate = gate.clone();
        thread::spawn(move || {
            gate.wait();
            apply(&client, Scheduler, "launch", start("t")).unwrap()
        })
    });
    let commits = clients.map(|c| c.join().unwrap());
    assert_eq!(
        commits
            .iter()
            .filter(|c| matches!(c, Commit::Applied(_)))
            .count(),
        1
    );
    let mut different = start("other");
    if let Change::PrepareStart { scope, .. } = &mut different {
        *scope = "src/disjoint".into()
    }
    assert!(matches!(
        apply(&s, Scheduler, "launch", different.clone()),
        Err(Error::KeyConflict)
    ));
    assert!(matches!(
        apply(&s, Scheduler, "other", different.clone()),
        Err(Error::Busy)
    ));
    let before = s.snapshot(&project).unwrap();
    assert_eq!(before.jobs.len(), 1);
    assert_eq!(before.cursor.get(), 7);
    apply(&s, Runtime, "failed", stop(1)).unwrap();
    apply(&s, Scheduler, "other", different).unwrap();
    let after = s.snapshot(&project).unwrap();
    assert_eq!(after.jobs.len(), 2);
    assert_eq!(after.jobs.iter().filter(|j| !j.released).count(), 1);
}

#[test]
fn restored_metadata_does_not_spend_the_new_cache_budget() {
    let dir = tempdir().unwrap();
    let s = open(&dir.path().join("source"));
    put(&s, "archive", true).unwrap();
    // Simulate a full budget without allocating 100 MiB in the test.
    s.call(|db| {
        Ok(db
            .conn
            .execute_batch("UPDATE artifacts SET size=104857600")?)
    })
    .unwrap();
    assert!(matches!(put(&s, "new", false), Err(Error::Limit)));
    let restored = Store::restore(s.backup().unwrap(), dir.path().join("copy")).unwrap();
    assert!(matches!(
        restored.artifact(&p(), "archive"),
        Err(Error::Missing)
    ));
    put(&restored, "new", false).unwrap();
    assert_eq!(restored.artifact(&p(), "new").unwrap(), b"sanitized");
    restored
        .call(|db| {
            assert!(
                db.conn
                    .prepare(
                        "SELECT 1 FROM artifacts WHERE id='archive' AND present=0 AND protected=1"
                    )?
                    .exists([])?
            );
            Ok(())
        })
        .unwrap();
}

#[test]
fn upgrade_keeps_live_run_links_receipts_and_claims() {
    let dir = tempdir().unwrap();
    let home = dir.path().join("old");
    let s = Store::start(Database::open_at(&home, None, &MIGRATIONS[..3]).unwrap()).unwrap();
    s.register(project("p1")).unwrap();
    queue(&s, "t");
    apply(&s, Scheduler, "start", start("t")).unwrap();
    drop(s);
    let s = open(&home);
    let snapshot = s.snapshot(&p()).unwrap();
    assert!(snapshot.needs_recovery && !snapshot.jobs[0].released);
    assert_eq!(snapshot.jobs[0].state, RunState::Interrupted);
    assert!(matches!(
        apply(&s, Scheduler, "start", start("t")),
        Ok(Commit::Replayed(_))
    ));
    s.call(|db| {
        assert!(
            db.conn
                .pragma_query_value(None, "foreign_keys", |r| r.get::<_, bool>(0))?
        );
        assert!(!db.conn.prepare("PRAGMA foreign_key_check")?.exists([])?);
        Ok(())
    })
    .unwrap();
    assert_eq!(s.fixture_guard(&p(), &snapshot.jobs[0].run).unwrap(), None);
    apply(&s, Runtime, "release", stop(1)).unwrap();
    assert!(home.join("backup-v3-1.sqlite3").exists());
}

#[test]
fn only_an_armed_fixture_can_start_and_recovery_distinguishes_unarmed_intent() {
    let dir = tempdir().unwrap();
    let home = dir.path().join("state");
    let s = open(&home);
    for name in ["a", "b", "c"] {
        apply(
            &s,
            Human,
            &format!("create-{name}"),
            Change::CreateAgent {
                agent: id(name),
                name: name.into(),
            },
        )
        .unwrap();
        queue(&s, name);
        let result = apply(
            &s,
            Scheduler,
            &format!("start-{name}"),
            Change::LaunchFixture {
                task: id(name),
                expected: rev(3),
                run: id(name),
                agent: id(name),
                interactive: false,
            },
        );
        if name == "c" {
            assert!(matches!(result, Err(Error::Busy)));
        } else {
            result.unwrap();
        }
    }
    let generation = Generation::new(1).unwrap();
    assert!(matches!(
        apply(
            &s,
            Runtime,
            "skip-arm",
            Change::Started {
                run: id("a"),
                generation
            }
        ),
        Err(Error::Denied)
    ));
    apply(
        &s,
        Runtime,
        "arm",
        Change::ArmFixture {
            run: id("b"),
            generation,
            guard: [7; 32],
        },
    )
    .unwrap();
    drop(s);
    let s = open(&home);
    let snapshot = s.snapshot(&p()).unwrap();
    assert_eq!(snapshot.jobs.len(), 2);
    assert!(
        snapshot
            .jobs
            .iter()
            .all(|j| j.state == RunState::Interrupted && !j.released)
    );
    assert_eq!(snapshot.tasks[2].state, TaskState::Queued);
    assert_eq!(s.fixture_guard(&p(), &id("a")).unwrap(), Some([0; 32]));
    assert_eq!(s.fixture_guard(&p(), &id("b")).unwrap(), Some([7; 32]));
}

#[test]
fn lost_group_confirmation_enters_recovery_and_runs_keep_admission_order() {
    let dir = tempdir().unwrap();
    let home = dir.path().join("store");
    let s = open(&home);
    queue(&s, "z");
    queue(&s, "a");
    apply(&s, Scheduler, "first", start("z")).unwrap();
    let generation = Generation::new(1).unwrap();
    let run = id("run-z");
    apply(
        &s,
        Runtime,
        "lost",
        Change::InterruptFixture { run, generation },
    )
    .unwrap();
    let snapshot = s.snapshot(&p()).unwrap();
    assert!(snapshot.needs_recovery && !snapshot.jobs[0].released);
    assert_eq!(snapshot.jobs[0].state, RunState::Interrupted);
    assert!(matches!(
        apply(&s, Scheduler, "second", start("a")),
        Err(Error::Recovery)
    ));
    apply(
        &s,
        Runtime,
        "confirm",
        Change::ConfirmStopped {
            run: id("run-z"),
            generation,
            proof: [9; 32],
        },
    )
    .unwrap();
    apply(&s, Scheduler, "second", start("a")).unwrap();
    drop(s);
    let s = open(&home);
    assert_eq!(
        s.snapshot(&p()).unwrap().jobs.last().unwrap().run.as_str(),
        "run-a"
    );
}

#[test]
fn cumulative_snapshots_retry_and_rollback_without_double_billing() {
    use branchraft_domain::meter::{Basis, Reading, Source, Tokens, Usage};
    let dir = tempdir().unwrap();
    let home = dir.path().join("meter");
    let store = open(&home);
    queue(&store, "t");
    apply(&store, Scheduler, "go", start("t")).unwrap();
    let reading = |n: u64| Reading {
        tokens: Some(Tokens {
            input: n * 10,
            cached: n * 2,
            cache_write: n,
            output: n * 3,
            reasoning: None,
        }),
        estimate_usd_micros: Some(n * 50),
    };
    let record = |key: &str, n| Usage {
        id: id(key),
        source: Source::ClaudeShim,
        basis: Basis::Cumulative {
            session: id("synthetic"),
            baseline: Some(reading(10)),
        },
        reading: reading(n),
    };
    let run = id("run-t");
    let g = Generation::FIRST;
    let insert = |rows| store.ingest_usage(&p(), &run, g, rows);
    insert(vec![record("x", 12), record("y", 15), record("x", 12)]).unwrap();
    assert!(matches!(
        insert(vec![record("z", 17), record("y", 19)]),
        Err(Error::KeyConflict)
    ));
    assert!(matches!(insert(vec![record("z", 13)]), Err(Error::Invalid)));
    // A missing field must not erase the last known high-water mark.
    let mut no_cost = record("partial", 16);
    no_cost.reading.estimate_usd_micros = None;
    let mut lower_cost = record("rollback", 17);
    lower_cost.reading.estimate_usd_micros = Some(600);
    assert!(matches!(
        insert(vec![no_cost, lower_cost]),
        Err(Error::Invalid)
    ));
    let mut no_tokens = record("partial", 16);
    no_tokens.reading.tokens = None;
    let mut lower_tokens = record("rollback", 17);
    lower_tokens.reading.tokens = reading(13).tokens;
    assert!(matches!(
        insert(vec![no_tokens, lower_tokens]),
        Err(Error::Invalid)
    ));
    assert!(
        store
            .ingest_usage(
                &p(),
                &run,
                Generation::new(2).unwrap(),
                vec![record("z", 17)]
            )
            .is_err()
    );
    drop(store);
    let store = open(&home);
    let saved = store.observed_usage(&p(), &run, g).unwrap();
    assert_eq!(saved.records, 2);
    assert_eq!(saved.allocation, reading(5));
    assert!(saved.incomplete);
    assert_eq!(
        store
            .call(|db| Ok(db
                .conn
                .query_row("SELECT count(*) FROM charges", [], |row| row
                    .get::<_, u32>(0))?))
            .unwrap(),
        0
    );
}

#[test]
fn replacing_memory_invalidates_only_dependent_proofs_in_the_same_project() {
    use branchraft_domain::{
        PlanSpec,
        memory::{Draft, Kind, Verdict},
    };
    let dir = tempdir().unwrap();
    let s = open(&dir.path().join("memory"));
    let plan: PlanSpec =
        serde_json::from_str(include_str!("../../../fixtures/plans/shipping.json")).unwrap();
    s.register(project("p2")).unwrap();
    let submit = |key, cmd| apply(&s, Human, key, Change::Plan(cmd));
    submit("draft", Control::Propose(plan.clone())).unwrap();
    submit("ok", Control::Approve(plan.id, rev(1))).unwrap();
    let proposal = |replaces: Option<Revision>| Control::Suggest {
        task: id("cart"),
        draft: Box::new(Draft {
            name: "shipping.basis".into(),
            kind: Kind::BusinessRule,
            paths: vec!["src/cart.ts".into()],
            content: if replaces.is_none() {
                "Before coupon"
            } else {
                "After coupon"
            }
            .into(),
            replaces,
            check: Some("shipping-policy".into()),
            symbol: None,
            expires_at: None,
        }),
    };
    let decide = |n, v| Control::Decide {
        name: "shipping.basis".into(),
        revision: rev(n),
        verdict: v,
    };
    submit("first", proposal(None)).unwrap();
    assert!(matches!(
        apply(
            &s,
            Agent,
            "forged",
            Change::Plan(decide(1, Verdict::Approve))
        ),
        Err(Error::Denied)
    ));
    submit("accept", decide(1, Verdict::Approve)).unwrap();
    for name in ["cart", "quote"] {
        apply(
            &s,
            Scheduler,
            name,
            Change::ReserveTree(Reservation {
                dependency: None,
                task: id(name),
                expected: rev(3),
                agent: id(name),
                run: id(name),
                path: format!("/fixture/{name}"),
                base: "a".repeat(40),
                scopes: vec![format!("src/{name}.ts")],
                dirty: false,
            }),
        )
        .unwrap();
    }
    assert!(s.review_memory(&id("p2"), 0).unwrap().is_empty());
    assert!(s.briefing(&id("p2"), &id("cart")).is_err());
    assert!(s.briefing(&p(), &id("quote")).unwrap()[0].facts.is_empty());
    s.call(|db|{
        db.conn.execute_batch("INSERT INTO candidates(project,id,head_oid,candidate_oid,check_digest,policy_digest,manifest_digest,state)
            SELECT project,id,'base','oid','check','policy','manifest','building' FROM runs;
            INSERT INTO candidate_runs(project,candidate,run,position) SELECT project,id,id,0 FROM runs;
            UPDATE candidates SET state='checking';")?;
        Ok(())
    }).unwrap();
    submit("second", proposal(Some(rev(1)))).unwrap();
    assert!(submit("wrong", decide(2, Verdict::Approve)).is_err());
    submit("change", decide(2, Verdict::Supersede)).unwrap();
    assert!(matches!(
        submit("change", decide(2, Verdict::Supersede)),
        Ok(Commit::Replayed(_))
    ));
    let pages = s.briefing(&p(), &id("cart")).unwrap();
    assert!(pages[0].stale && !pages[0].acknowledged);
    assert_eq!(pages[0].facts[0].revision, rev(2));
    s.call(|db| {
        let conn = &db.conn;
        assert_eq!(
            conn.query_row("SELECT id FROM candidates WHERE state='stale'", [], |r| {
                r.get::<_, String>(0)
            })?,
            "cart"
        );
        assert_eq!(
            conn.query_row("SELECT count(*) FROM context_history", [], |r| r
                .get::<_, u32>(0))?,
            2
        );
        assert!(
            conn.execute("UPDATE candidates SET state='approved' WHERE id='cart'", [])
                .is_err()
        );
        Ok(())
    })
    .unwrap();
    assert!(submit("stale", decide(1, Verdict::Forget)).is_err());
    submit("forget", decide(2, Verdict::Forget)).unwrap();
    assert!(
        s.scoped_search(&p(), &id("cart"), "coupon")
            .unwrap()
            .is_empty()
    );
    assert!(s.review_memory(&p(), 0).unwrap().is_empty());
    s.call(|db| {
        assert_eq!(
            db.conn.query_row(
                "SELECT count(*) FROM fact_revisions WHERE content!=''",
                [],
                |r| r.get::<_, u32>(0)
            )?,
            0
        );
        Ok(())
    })
    .unwrap();
}

#[test]
fn pre_memory_planning_runs_get_one_initial_briefing_on_upgrade() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("old");
    let s = Store::start(Database::open_at(&path, None, &MIGRATIONS[..9]).unwrap()).unwrap();
    s.register(project("p1")).unwrap();
    let plan: branchraft_domain::PlanSpec =
        serde_json::from_str(include_str!("../../../fixtures/plans/shipping.json")).unwrap();
    apply(
        &s,
        Human,
        "plan",
        Change::Plan(Control::Propose(plan.clone())),
    )
    .unwrap();
    apply(
        &s,
        Human,
        "accept",
        Change::Plan(Control::Approve(plan.id, rev(1))),
    )
    .unwrap();
    s.call(|db|{
        db.conn.execute_batch("INSERT INTO agents(project,id,display_name,role) VALUES('p1','cart','cart','fixture');
            INSERT INTO runs(project,id,task,attempt,agent,generation,mode,provider,state,base_oid,frozen_oid)
            VALUES('p1','existing','cart',1,'cart',1,'managed','fixture','frozen','base','frozen');")?;
        Ok(())
    }).unwrap();
    drop(s);
    let s = open(&path);
    for _ in 0..2 {
        s.initialize_memory(&p()).unwrap();
    }
    let legacy = s.cost_report(&p(), Default::default()).unwrap();
    assert_eq!(legacy.attempts[0].profile.as_str(), "legacy");
    assert_eq!(
        legacy.attempts[0].outcome,
        branchraft_domain::accounting::Outcome::Frozen
    );
    assert!(legacy.totals.spend.actual.is_none());
    assert!(matches!(
        s.route_receipt(&p(), id("existing")),
        Err(Error::Missing)
    ));
    let b = &s.briefing(&p(), &id("existing")).unwrap()[0];
    assert!(b.acknowledged && !b.stale && b.facts.is_empty());
    assert_eq!(s.memory_inventory(&p()).unwrap(), (0, 0, 1));
    assert_eq!(
        s.call(|db| Ok(db
            .conn
            .query_row("SELECT memory_version FROM runs", [], |r| r
                .get::<_, u32>(0))?))
            .unwrap(),
        1
    );
}

#[test]
fn durable_routing_uses_pinned_prices_and_rejects_forged_evidence() {
    use branchraft_domain::{
        accounting::*,
        meter::{Basis, Reading, Source, Tokens, Usage},
    };
    let dir = tempdir().unwrap();
    let path = dir.path().join("rates");
    let s = open(&path);
    let plan: branchraft_domain::PlanSpec =
        serde_json::from_str(include_str!("../../../fixtures/plans/shipping.json")).unwrap();
    apply(
        &s,
        Human,
        "plan",
        Change::Plan(Control::Propose(plan.clone())),
    )
    .unwrap();
    apply(
        &s,
        Human,
        "ok",
        Change::Plan(Control::Approve(plan.id, rev(1))),
    )
    .unwrap();
    let configure = Change::Plan(Control::Configure {
        task: id("cart"),
        preference: Box::default(),
    });
    assert!(matches!(
        apply(&s, Agent, "forged", configure),
        Err(Error::Denied)
    ));
    apply(
        &s,
        Scheduler,
        "run",
        Change::ReserveTree(Reservation {
            dependency: None,
            task: id("cart"),
            expected: rev(3),
            agent: id("cart"),
            run: id("run"),
            path: "/fixture/cart".into(),
            base: "a".repeat(40),
            scopes: vec!["src/cart.ts".into()],
            dirty: false,
        }),
    )
    .unwrap();
    let usage = Usage {
        id: id("e1"),
        source: Source::Fixture,
        basis: Basis::Delta,
        reading: Reading {
            tokens: Some(Tokens {
                input: 1000,
                cached: 400,
                cache_write: 0,
                output: 100,
                reasoning: Some(50),
            }),
            estimate_usd_micros: None,
        },
    };
    s.ingest_usage(
        &p(),
        &id("run"),
        Generation::FIRST,
        vec![usage.clone(), usage],
    )
    .unwrap();
    let charge = Change::Plan(Control::Charge(Box::new(Charge {
        source: id("manual"),
        reference: id("receipt"),
        run: Some(id("run")),
        amount_micros: id("45"),
        currency: id("USD"),
        corrects: None,
    })));
    assert!(matches!(
        apply(&s, Agent, "agent", charge.clone()),
        Err(Error::Denied)
    ));
    apply(&s, Human, "bill", charge).unwrap();
    drop(s);
    let s = open(&path);
    s.register(project("p2")).unwrap();
    let report = s.cost_report(&p(), Interval::default()).unwrap();
    let obs = &report.attempts[0].usage;
    assert_eq!(obs.records, 1);
    assert_eq!(obs.estimate_source.as_deref(), Some("rate:example-v1"));
    assert_eq!(obs.estimate_usd_micros.unwrap().get(), 90);
    assert!(obs.incomplete);
    assert_eq!(report.totals.spend.actual.unwrap().micros.get(), 45);
    assert_eq!(
        s.route_receipt(&p(), id("run")).unwrap().selected,
        Some(id("B"))
    );
    assert!(s.route_receipt(&id("p2"), id("run")).is_err());
    let foreign = s.cost_report(&id("p2"), Interval::default()).unwrap();
    assert!(foreign.charges.is_empty() && foreign.attempts.is_empty());
}

#[test]
fn sqlite_full_rolls_back_a_mutation_and_preserves_the_prior_receipt() {
    let root = tempdir().unwrap();
    let s = open(&root.path().join("full"));
    apply(&s, Human, "before", create("retained")).unwrap();
    s.call(|db| {
        let pages: u32 = db
            .conn
            .pragma_query_value(None, "page_count", |r| r.get(0))?;
        db.conn.pragma_update(None, "max_page_count", pages)?;
        Ok(())
    })
    .unwrap();
    let mut full = false;
    for n in 0..100 {
        let before = s.snapshot(&p()).unwrap();
        let result = apply(
            &s,
            Human,
            &format!("fill_{n}"),
            Change::CreateTask {
                task: id(&format!("task_{n}")),
                outcome: "local fixture data ".repeat(100),
            },
        );
        match result {
            Ok(_) => {}
            Err(Error::Sql(rusqlite::Error::SqliteFailure(code, _)))
                if code.code == rusqlite::ErrorCode::DiskFull =>
            {
                let after = s.snapshot(&p()).unwrap();
                assert_eq!(after.cursor, before.cursor);
                assert_eq!(after.tasks.len(), before.tasks.len());
                full = true;
                break;
            }
            other => panic!("unexpected result {other:?}"),
        }
    }
    assert!(full, "SQLite page limit must exercise SQLITE_FULL");
    s.call(|db| {
        db.conn.pragma_update(None, "max_page_count", 1073741823)?;
        let result: String = db
            .conn
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        assert_eq!(result, "ok");
        Ok(())
    })
    .unwrap();
    assert!(matches!(
        apply(&s, Human, "before", create("retained")).unwrap(),
        Commit::Replayed(_)
    ));
    apply(&s, Human, "after", create("after_capacity_restored")).unwrap();
}
