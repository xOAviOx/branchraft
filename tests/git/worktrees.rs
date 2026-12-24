mod factory;
use branchraft_git::{Admission, DirtyPolicy, Error, Repository};
use branchraft_store::{Error as StoreError, Phase, Store};
use factory::*;
use std::{
    fs,
    sync::{Arc, Barrier},
    thread,
};

#[test]
fn race_has_one_owner_and_no_partial_claims() {
    let f = Fixture::new();
    let (store, repo) = f.open();
    let barrier = Arc::new(Barrier::new(2));
    let workers = ["a", "b"].map(|name| {
        let a = queue(&store, &repo, name, &["src/cart/"]);
        let repo = repo.clone();
        let barrier = barrier.clone();
        thread::spawn(move || {
            barrier.wait();
            repo.admit(a)
        })
    });
    let results = workers.map(|t| t.join().unwrap());
    assert_eq!(
        results
            .iter()
            .filter(|r| matches!(r, Ok(Admission::Fresh(_))))
            .count(),
        1
    );
    assert_eq!(
        results
            .iter()
            .filter(|r| matches!(r, Err(Error::Store(StoreError::ScopeBusy))))
            .count(),
        1
    );
    let a = queue(&store, &repo, "third", &["src/cart2/", "src/cart/view"]);
    assert!(matches!(
        repo.admit(a.clone()),
        Err(Error::Store(StoreError::ScopeBusy))
    ));
    let mut disjoint = a.clone();
    disjoint.scopes.pop();
    let second = writer(&repo, &disjoint);
    assert!(matches!(repo.admit(disjoint), Ok(Admission::Replayed(_))));
    assert_eq!(repo.inventory().unwrap().len(), 2);
    assert_eq!(fs::read_dir(&f.trees).unwrap().count(), 2);
    assert!(second.path().join("src/cart/view").is_file());
}

#[test]
fn freeze_preserves_the_index_and_snapshots_all_final_changes() {
    let f = Fixture::new();
    let (store, repo) = f.open();
    let a = queue(&store, &repo, "snapshot", &["src/cart/"]);
    let w = writer(&repo, &a);
    let p = w.path().to_owned();
    fs::write(p.join("src/cart/view"), "committed").unwrap();
    git(&p, &["commit", "-am", "intermediate"]);
    let detached = git(&p, &["rev-parse", "HEAD"]);
    fs::write(p.join("src/cart/view"), "staged").unwrap();
    git(&p, &["add", "src/cart/view"]);
    fs::write(p.join("src/cart/view"), "final").unwrap();
    fs::remove_file(p.join("src/cart/delete")).unwrap();
    fs::write(p.join("src/cart/new file"), "new").unwrap();
    let changes = repo.inspect(&a.run).unwrap();
    assert_eq!(changes.committed, ["src/cart/view"]);
    assert_eq!(changes.staged, ["src/cart/view"]);
    assert_eq!(changes.deleted, ["src/cart/delete"]);
    assert!(changes.unstaged.contains(&"src/cart/view".to_owned()));
    assert_eq!(changes.untracked, ["src/cart/new file"]);
    let snap = w.freeze().unwrap();
    assert_eq!(repo.reconcile(&a.run).unwrap(), snap);
    assert_eq!(
        git(&p, &["show", &format!("{}:src/cart/view", snap.oid)]),
        "final"
    );
    assert_eq!(
        git(&p, &["show", &format!("{}:src/cart/new file", snap.oid)]),
        "new"
    );
    assert_eq!(git(&p, &["ls-tree", &snap.oid, "src/cart/delete"]), "");
    assert_eq!(git(&p, &["rev-parse", &format!("{}^", snap.oid)]), f.base);
    assert_eq!(git(&p, &["show", ":src/cart/view"]), "staged");
    assert_eq!(git(&p, &["rev-parse", "HEAD"]), detached);
    assert_eq!(
        git(&f.source, &["show-ref", "--heads"]),
        format!("{} refs/heads/main", f.base)
    );
    let record = repo.inventory().unwrap().pop().unwrap();
    assert_eq!(record.phase, Phase::Frozen);
    assert!(record.job.released);
    let next = queue(&store, &repo, "next", &["src/cart/view"]);
    let _next = writer(&repo, &next);
}

#[test]
fn dirty_source_requires_explicit_policy_and_stays_byte_identical() {
    let f = Fixture::new();
    let store = Store::open(&f.home).unwrap();
    let source = &f.source;
    fs::write(source.join("unrelated"), "user stage").unwrap();
    git(source, &["add", "unrelated"]);
    fs::write(source.join("unrelated"), "user work").unwrap();
    fs::write(source.join("new"), "user untracked").unwrap();
    let index = fs::read(source.join(".git/index")).unwrap();
    assert!(matches!(
        Repository::open(store.clone(), source, &f.trees, DirtyPolicy::Refuse),
        Err(Error::Dirty)
    ));
    let repo =
        Repository::open(store.clone(), source, &f.trees, DirtyPolicy::CommittedOnly).unwrap();
    let a = queue(&store, &repo, "dirty", &["unrelated"]);
    let w = writer(&repo, &a);
    assert!(repo.inventory().unwrap()[0].source_dirty);
    assert!(!w.path().join("new").exists());
    assert_eq!(fs::read(w.path().join("unrelated")).unwrap(), b"stable");
    fs::write(w.path().join("unrelated"), "fixture").unwrap();
    w.freeze().unwrap();
    assert_eq!(fs::read(source.join(".git/index")).unwrap(), index);
    assert_eq!(fs::read(source.join("unrelated")).unwrap(), b"user work");
    assert_eq!(fs::read(source.join("new")).unwrap(), b"user untracked");
    assert_eq!(git(source, &["rev-parse", "HEAD"]), f.base);
}

#[test]
fn linked_checkouts_contend_for_one_canonical_namespace() {
    let f = Fixture::new();
    let (store, repo) = f.open();
    let linked = f.source.with_file_name("other linked checkout");
    git(
        &f.source,
        &[
            "worktree",
            "add",
            "--detach",
            linked.to_str().unwrap(),
            "HEAD",
        ],
    );
    let other = Repository::open(store.clone(), &linked, &f.trees, DirtyPolicy::Refuse).unwrap();
    assert_eq!(other.project(), repo.project());
    let owner = queue(&store, &repo, "one", &["src/cart/", "Café/"]);
    let _w = writer(&repo, &owner);
    for (n, scope) in ["SRC/cart/view", "src/", "cafe\u{301}/child"]
        .iter()
        .enumerate()
    {
        let a = queue(&store, &other, &format!("alias{n}"), &[scope]);
        assert!(matches!(
            other.admit(a),
            Err(Error::Store(StoreError::ScopeBusy))
        ));
    }
    assert_eq!(repo.inventory().unwrap().len(), 1);
}

#[test]
fn both_rename_endpoints_must_be_declared() {
    for (name, paths, missing) in [
        ("from", vec!["src/cart/"], Some("elsewhere")),
        ("to", vec!["elsewhere"], Some("src/cart/view")),
        ("both", vec!["src/cart/", "elsewhere"], None),
    ] {
        let f = Fixture::new();
        let (store, repo) = f.open();
        let a = queue(&store, &repo, name, &paths);
        let w = writer(&repo, &a);
        let dir = w.path().to_owned();
        git(&dir, &["mv", "src/cart/view", "elsewhere"]);
        let changes = repo.inspect(&a.run).unwrap();
        assert_eq!(changes.staged, ["elsewhere", "src/cart/view"]);
        if let Some(path) = missing {
            assert_eq!(changes.violations, [path]);
            assert!(matches!(w.freeze(), Err(Error::Scope)));
            let held = repo.inventory().unwrap().pop().unwrap();
            assert_eq!(held.phase, Phase::Held);
            assert_eq!(held.reason.as_deref(), Some("scope_violation"));
            assert!(!held.job.released);
            assert_eq!(fs::read(dir.join("elsewhere")).unwrap(), b"base");
        } else {
            assert!(changes.allowed());
            w.freeze().unwrap();
        }
    }
}

#[test]
fn ignored_secret_committed_and_untracked_files_hold_the_attempt() {
    let f = Fixture::new();
    let (store, repo) = f.open();
    let a = queue(&store, &repo, "outside", &["src/cart/"]);
    let w = writer(&repo, &a);
    let dir = w.path().to_owned();
    fs::write(dir.join("unrelated"), "outside").unwrap();
    git(&dir, &["commit", "-am", "off-scope"]);
    for name in ["another", "src/cart/file.tmp", "src/cart/.env"] {
        fs::write(dir.join(name), "fixture").unwrap();
    }
    let changes = repo.inspect(&a.run).unwrap();
    assert_eq!(changes.ignored, ["src/cart/file.tmp"]);
    assert_eq!(
        changes.violations,
        ["another", "src/cart/.env", "src/cart/file.tmp", "unrelated"]
    );
    assert!(matches!(w.freeze(), Err(Error::Scope)));
    assert!(dir.join("src/cart/.env").is_file());
    assert_eq!(git(&dir, &["for-each-ref", "refs/branchraft/"]), "");
    assert!(!repo.inventory().unwrap()[0].job.released);
}

#[test]
fn symlinks_and_hidden_index_flags_are_held() {
    for kind in ["symlink", "hardlink", "assume-unchanged", "skip-worktree"] {
        let f = Fixture::new();
        let (store, repo) = f.open();
        let a = queue(&store, &repo, kind, &["src/cart/"]);
        let w = writer(&repo, &a);
        let dir = w.path().to_owned();
        let dst = dir.join("src/cart/new");
        let target = f.source.join("unrelated");
        match kind {
            "symlink" => std::os::unix::fs::symlink(&target, dst).unwrap(),
            "hardlink" => fs::hard_link(&target, dst).unwrap(),
            flag => {
                git(&dir, &["update-index", &format!("--{flag}"), "unrelated"]);
                fs::write(dir.join("unrelated"), "hidden").unwrap();
            }
        }
        assert!(matches!(w.freeze(), Err(Error::Unsupported)));
        assert!(dir.exists());
        assert_eq!(fs::read(&target).unwrap(), b"stable");
        assert_eq!(repo.inventory().unwrap()[0].phase, Phase::Held);
    }
}

#[test]
fn owner_token_or_directory_substitution_never_grants_authority() {
    let f = Fixture::new();
    let (store, repo) = f.open();
    let a = queue(&store, &repo, "substitution", &["src/"]);
    let w = writer(&repo, &a);
    let dir = w.path().to_owned();
    let admin = std::path::PathBuf::from(git(&dir, &["rev-parse", "--absolute-git-dir"]));
    let lock = admin.join("locked");
    let saved = fs::read(&lock).unwrap();
    fs::write(&lock, "stranger").unwrap();
    assert!(matches!(repo.inspect(&a.run), Err(Error::Ownership)));
    fs::write(lock, saved).unwrap();
    let moved = f.trees.join("preserved");
    fs::rename(&dir, &moved).unwrap();
    fs::create_dir(&dir).unwrap();
    fs::copy(moved.join(".git"), dir.join(".git")).unwrap();
    fs::write(dir.join("unrelated"), "foreign").unwrap();
    assert!(matches!(w.freeze(), Err(Error::Ownership)));
    assert_eq!(fs::read(dir.join("unrelated")).unwrap(), b"foreign");
    assert!(moved.join("src/cart/view").is_file());
    assert!(!repo.inventory().unwrap()[0].job.released);
}

#[test]
fn interrupted_dirty_writer_stays_owned_across_reopens() {
    let f = Fixture::new();
    let (run, dir, token) = {
        let (store, repo) = f.open();
        let a = queue(&store, &repo, "abandon", &["src/cart/"]);
        let w = writer(&repo, &a);
        fs::write(w.path().join("outside"), "retain").unwrap();
        (
            a.run,
            w.path().to_owned(),
            repo.inventory().unwrap().pop().unwrap().owner,
        )
    };
    for _ in 0..2 {
        let (_store, repo) = f.open();
        let item = repo.inventory().unwrap().pop().unwrap();
        assert_eq!(item.owner, token);
        assert_eq!(item.phase, Phase::Held);
        assert!(!item.job.released);
        assert_eq!(repo.inspect(&run).unwrap().violations, ["outside"]);
        assert!(matches!(repo.reconcile(&run), Err(Error::Unconfirmed)));
        assert_eq!(fs::read(dir.join("outside")).unwrap(), b"retain");
    }
}

#[test]
fn existing_ref_cannot_be_overwritten_on_publication_or_recovery() {
    let f = Fixture::new();
    let (run, reference) = {
        let (store, repo) = f.open();
        let a = queue(&store, &repo, "collision", &["src/cart/"]);
        let w = writer(&repo, &a);
        let reference = format!(
            "refs/branchraft/runs/{}",
            repo.inventory().unwrap()[0].owner
        );
        git(&f.source, &["update-ref", &reference, &f.base]);
        assert!(matches!(w.freeze(), Err(Error::Unconfirmed)));
        (a.run, reference)
    };
    let (_store, repo) = f.open();
    assert!(matches!(repo.reconcile(&run), Err(Error::Unconfirmed)));
    assert_eq!(git(&f.source, &["rev-parse", &reference]), f.base);
    assert!(!repo.inventory().unwrap()[0].job.released);
}

#[test]
fn restart_only_finalizes_a_matching_publication_once() {
    use branchraft_domain::Authority;
    use branchraft_store::{Actor, Change, TreeStep};
    let f = Fixture::new();
    let (run, reference, oid) = {
        let (store, repo) = f.open();
        let a = queue(&store, &repo, "pending", &["src/cart/"]);
        let w = writer(&repo, &a);
        fs::write(w.path().join("src/cart/view"), "pending").unwrap();
        git(w.path(), &["commit", "-am", "pending"]);
        let oid = git(w.path(), &["rev-parse", "HEAD"]);
        let item = repo.inventory().unwrap().pop().unwrap();
        store
            .apply(
                repo.project(),
                &Actor {
                    principal: "fixture".into(),
                    authority: Authority::Integrator,
                },
                &String::from("intent").try_into().unwrap(),
                Change::Worktree {
                    run: a.run.clone(),
                    generation: item.job.generation,
                    step: TreeStep::Seal { oid: oid.clone() },
                },
            )
            .unwrap();
        (a.run, format!("refs/branchraft/runs/{}", item.owner), oid)
    };
    {
        let (_store, repo) = f.open();
        assert!(matches!(repo.reconcile(&run), Err(Error::Unconfirmed)));
        assert!(!repo.inventory().unwrap()[0].job.released);
        assert!(git(&f.source, &["for-each-ref", &reference]).is_empty());
    }
    git(
        &f.source,
        &["update-ref", &reference, &oid, &"0".repeat(40)],
    );
    let mut revision = None;
    for _ in 0..2 {
        let (_store, repo) = f.open();
        assert_eq!(repo.reconcile(&run).unwrap().oid, oid);
        let item = repo.inventory().unwrap().pop().unwrap();
        assert_eq!(item.phase, Phase::Frozen);
        assert!(item.job.released);
        assert_eq!(
            *revision.get_or_insert(item.job.revision),
            item.job.revision
        );
    }
}

#[test]
fn refuse_unsafe_roots_and_filters_and_skip_hooks() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let f = Fixture::new();
    let store = Store::open(&f.home).unwrap();
    let open = |root: &std::path::Path| {
        Repository::open(store.clone(), &f.source, root, DirtyPolicy::Refuse)
    };
    assert!(matches!(
        open(&f.source.join("unsafe")),
        Err(Error::Invalid)
    ));
    let alias = f.trees.with_file_name("alias");
    symlink(&f.source, &alias).unwrap();
    assert!(matches!(open(&alias), Err(Error::Ownership)));
    git(&f.source, &["config", "filter.bad.clean", "false"]);
    assert!(matches!(open(&f.trees), Err(Error::Unsupported)));
    git(&f.source, &["config", "--unset", "filter.bad.clean"]);
    let hook = f.source.join(".git/hooks/post-checkout");
    fs::write(&hook, "#!/bin/sh\nexit 1\n").unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o700)).unwrap();
    let repo = open(&f.trees).unwrap();
    let a = queue(&store, &repo, "hook", &["src/"]);
    writer(&repo, &a).quarantine().unwrap();
    assert_eq!(repo.inventory().unwrap()[0].phase, Phase::Held);
}

#[test]
fn force_added_ignored_output_is_never_imported() {
    let f = Fixture::new();
    let (store, repo) = f.open();
    let a = queue(&store, &repo, "ignored", &["src/cart/"]);
    let w = writer(&repo, &a);
    let name = "src/cart/build.tmp";
    fs::write(w.path().join(name), "fixture").unwrap();
    git(w.path(), &["add", "--force", name]);
    assert_eq!(repo.inspect(&a.run).unwrap().ignored, [name]);
    assert!(matches!(w.freeze(), Err(Error::Scope)));
    assert_eq!(git(&f.source, &["for-each-ref", "refs/branchraft/"]), "");
}

#[test]
fn a_failure_after_allocation_retains_evidence_and_blocks_reuse() {
    let f = Fixture::new();
    let (store, repo) = f.open();
    let a = queue(&store, &repo, "failed", &["src/cart/"]);
    let b = queue(&store, &repo, "other", &["src/cart/"]);
    let parent = f.source.join(".git/worktrees");
    fs::write(&parent, "unrelated data").unwrap();
    assert!(matches!(repo.admit(a.clone()), Err(Error::Git)));
    let held = repo.inventory().unwrap().pop().unwrap();
    assert_eq!(held.phase, Phase::Held);
    assert!(!held.job.released);
    assert_eq!(held.reason.as_deref(), Some("creation_failed"));
    assert!(matches!(repo.admit(a), Ok(Admission::Replayed(_))));
    assert!(matches!(
        repo.admit(b),
        Err(Error::Store(StoreError::Recovery))
    ));
    assert_eq!(fs::read(parent).unwrap(), b"unrelated data");
}

#[test]
fn ancestor_and_child_contend_while_a_sibling_proceeds() {
    let f = Fixture::new();
    let (store, repo) = f.open();
    let barrier = Arc::new(Barrier::new(3));
    let workers = [
        ("folder", "src/cart/"),
        ("file", "src/cart/view"),
        ("sibling", "src/cart2/"),
    ]
    .map(|(id, scope)| {
        let a = queue(&store, &repo, id, &[scope]);
        let repo = repo.clone();
        let barrier = barrier.clone();
        thread::spawn(move || {
            barrier.wait();
            repo.admit(a)
        })
    });
    let [first, second, sibling] = workers.map(|t| t.join().unwrap());
    assert!(matches!(sibling, Ok(Admission::Fresh(_))));
    assert!(matches!(
        (first, second),
        (
            Ok(Admission::Fresh(_)),
            Err(Error::Store(StoreError::ScopeBusy))
        ) | (
            Err(Error::Store(StoreError::ScopeBusy)),
            Ok(Admission::Fresh(_))
        )
    ));
    assert_eq!(repo.inventory().unwrap().len(), 2);
}

#[test]
fn a_redirected_worktree_registry_is_rejected_before_writing() {
    let f = Fixture::new();
    let (store, repo) = f.open();
    let a = queue(&store, &repo, "redirect", &["src/"]);
    let external = f.trees.with_file_name("external");
    fs::create_dir(&external).unwrap();
    std::os::unix::fs::symlink(&external, f.source.join(".git/worktrees")).unwrap();
    assert!(matches!(repo.admit(a), Err(Error::Unsupported)));
    assert!(repo.inventory().unwrap().is_empty());
    assert_eq!(fs::read_dir(&external).unwrap().count(), 0);
}

#[test]
fn hidden_source_changes_require_committed_only_consent() {
    for flag in ["--assume-unchanged", "--skip-worktree"] {
        let f = Fixture::new();
        let (store, repo) = f.open();
        let a = queue(&store, &repo, "hidden", &["src/"]);
        git(&f.source, &["update-index", flag, "unrelated"]);
        fs::write(f.source.join("unrelated"), "local").unwrap();
        assert!(matches!(repo.admit(a.clone()), Err(Error::Dirty)));
        assert!(matches!(
            Repository::open(store.clone(), &f.source, &f.trees, DirtyPolicy::Refuse),
            Err(Error::Dirty)
        ));
        let committed =
            Repository::open(store, &f.source, &f.trees, DirtyPolicy::CommittedOnly).unwrap();
        let w = writer(&committed, &a);
        assert!(committed.inventory().unwrap()[0].source_dirty);
        assert_eq!(fs::read(w.path().join("unrelated")).unwrap(), b"stable");
    }
}

#[test]
fn managed_root_cannot_nest_inside_another_checkout() {
    let f = Fixture::new();
    let (store, _repo) = f.open();
    let linked = f.source.with_file_name("linked");
    git(
        &f.source,
        &[
            "worktree",
            "add",
            "--detach",
            linked.to_str().unwrap(),
            "HEAD",
        ],
    );
    for (src, other) in [(&linked, &f.source), (&f.source, &linked)] {
        let nested = other.join("nested");
        assert!(matches!(
            Repository::open(store.clone(), src, &nested, DirtyPolicy::Refuse),
            Err(Error::Invalid)
        ));
        assert!(!nested.exists());
    }
}

#[test]
fn committed_only_replay_keeps_the_original_observation() {
    let f = Fixture::new();
    let store = Store::open(&f.home).unwrap();
    let repo = Repository::open(
        store.clone(),
        &f.source,
        &f.trees,
        DirtyPolicy::CommittedOnly,
    )
    .unwrap();
    let mut a = queue(&store, &repo, "replay", &["src/"]);
    let _writer = writer(&repo, &a);
    fs::write(f.source.join("unrelated"), "local").unwrap();
    let Ok(Admission::Replayed(record)) = repo.admit(a.clone()) else {
        panic!("expected replay")
    };
    assert!(!record.source_dirty);
    a.scopes = vec!["unrelated".into()];
    assert!(matches!(
        repo.admit(a),
        Err(Error::Store(StoreError::KeyConflict))
    ));
    assert_eq!(repo.inventory().unwrap().len(), 1);
}
