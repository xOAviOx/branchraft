//! Inject process boundaries at the persisted Git intent. Recovery observes the
//! actual ref and never repeats the external mutation.
use super::*;
use branchraft_domain::memory::{Draft, Kind, Verdict};
use std::{os::unix::fs::PermissionsExt, path::Path};
fn root_path(root: &tempfile::TempDir) -> std::path::PathBuf {
    std::fs::set_permissions(root.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    root.path().canonicalize().unwrap()
}

fn key(s: &str) -> MutationKey {
    s.to_owned().try_into().unwrap()
}
fn invoke(c: &mut Coordinator, s: &str, op: DeliveryAction) -> DeliveryView {
    let Reply::Delivery { view } = c
        .host(&key(s), PlanAction::Delivery { command: op })
        .unwrap()
    else {
        panic!()
    };
    *view
}
#[test]
fn draft_inspection_is_readable_before_owner_approval() {
    let root = tempfile::tempdir().unwrap();
    let path = root_path(&root);
    let store = Store::open(path.join("state")).unwrap();
    let mut c = Coordinator::open(store, &path, Tickets::default()).unwrap();
    c.host(&key("draft"), PlanAction::Shipping).unwrap();
    let draft = invoke(&mut c, "read", DeliveryAction::Inspect);
    assert!(draft.head.is_none() && draft.proof.is_none());
    assert!(
        c.host(
            &key("run"),
            PlanAction::Delivery {
                command: DeliveryAction::Sample
            }
        )
        .is_err()
    );
}
fn prepared(root: &Path) -> Coordinator {
    let store = Store::open(root.join("state")).unwrap();
    let mut c = Coordinator::open(store, root, Tickets::default()).unwrap();
    c.host(&key("plan"), PlanAction::Shipping).unwrap();
    c.host(
        &key("ok"),
        PlanAction::Approve {
            plan: "shipping-v1".to_owned().try_into().unwrap(),
            revision: branchraft_domain::Revision::FIRST,
        },
    )
    .unwrap();
    invoke(&mut c, "init", DeliveryAction::Initialize);
    invoke(&mut c, "sample", DeliveryAction::Sample);
    let v = invoke(&mut c, "verify", DeliveryAction::Verify)
        .proof
        .unwrap();
    let v = invoke(
        &mut c,
        "policy",
        DeliveryAction::Choose {
            policy: ShippingPolicy::After,
            candidate: v.candidate,
            digest: v.digest,
        },
    )
    .proof
    .unwrap();
    let v = invoke(
        &mut c,
        "repair",
        DeliveryAction::Repair {
            candidate: v.candidate,
            digest: v.digest,
        },
    )
    .proof
    .unwrap();
    invoke(
        &mut c,
        "approve",
        DeliveryAction::Approve {
            candidate: v.candidate,
            digest: v.digest,
        },
    );
    c
}
#[test]
fn crash_before_ref_update_holds_the_candidate_and_requires_new_approval() {
    let root = tempfile::tempdir().unwrap();
    let path = root_path(&root);
    let c = prepared(&path);
    let q = c
        .store
        .delivery_proof(c.repo.project(), None)
        .unwrap()
        .unwrap()
        .proof;
    c.store
        .delivery_intent(c.repo.project(), q.candidate.clone(), q.digest)
        .unwrap();
    assert_eq!(
        c.store.delivery_promotions(c.repo.project()).unwrap().len(),
        1
    );
    drop(c);
    let store = Store::open(path.join("state")).unwrap();
    let c = Coordinator::open(store, &path, Tickets::default()).unwrap();
    assert_eq!(c.repo.integration_head().unwrap(), q.head);
    assert!(c.schedule().unwrap().paused);
    assert_eq!(
        c.store
            .delivery_proof(c.repo.project(), None)
            .unwrap()
            .unwrap()
            .proof
            .state,
        "stale"
    );
    assert!(
        c.store
            .delivery_promotions(c.repo.project())
            .unwrap()
            .is_empty()
    );
}
#[test]
fn crash_after_ref_update_finalizes_once_even_if_memory_changed() {
    let root = tempfile::tempdir().unwrap();
    let path = root_path(&root);
    let c = prepared(&path);
    let q = c
        .store
        .delivery_proof(c.repo.project(), None)
        .unwrap()
        .unwrap()
        .proof;
    c.store
        .delivery_intent(c.repo.project(), q.candidate.clone(), q.digest.clone())
        .unwrap();
    c.repo.advance_integration(&q.head, &q.oid).unwrap();
    // Simulate a policy event committed after Git's observed CAS, before the
    // result transaction. This previously made the SQL recovery trigger fail.
    c.store
        .delivery_choose(
            c.repo.project(),
            q.candidate.clone(),
            q.digest,
            ShippingPolicy::Before,
        )
        .unwrap();
    assert_eq!(
        c.store
            .delivery_proof(c.repo.project(), None)
            .unwrap()
            .unwrap()
            .proof
            .state,
        "stale"
    );
    drop(c);
    for _ in 0..2 {
        let store = Store::open(path.join("state")).unwrap();
        let c = Coordinator::open(store, &path, Tickets::default()).unwrap();
        assert_eq!(c.repo.integration_head().unwrap(), q.oid);
        assert_eq!(
            c.store
                .delivery_proof(c.repo.project(), None)
                .unwrap()
                .unwrap()
                .proof
                .state,
            "promoted"
        );
        assert!(
            c.schedule()
                .unwrap()
                .tasks
                .iter()
                .all(|t| t.state == TaskState::Accepted)
        );
        assert!(
            c.store
                .delivery_promotions(c.repo.project())
                .unwrap()
                .is_empty()
        );
    }
}
#[test]
fn initialization_intent_reconciles_only_the_recorded_baseline() {
    let root = tempfile::tempdir().unwrap();
    let path = root_path(&root);
    let store = Store::open(path.join("state")).unwrap();
    let repo = Repository::fixture(store.clone(), &path).unwrap();
    repo.initialization_available().unwrap();
    store
        .delivery_register(repo.project(), repo.baseline().to_owned())
        .unwrap();
    repo.initialize_target().unwrap();
    assert!(!store.delivery_owned(repo.project()).unwrap());
    let p = repo.project().clone();
    drop(repo);
    drop(store);
    let store = Store::open(path.join("state")).unwrap();
    let _c = Coordinator::open(store.clone(), &path, Tickets::default()).unwrap();
    assert!(store.delivery_owned(&p).unwrap());
}
#[test]
fn changed_check_checkout_is_retained_and_cannot_supply_evidence() {
    let root = tempfile::tempdir().unwrap();
    let path = root_path(&root);
    let store = Store::open(path.join("state")).unwrap();
    let repo = Repository::fixture(store, &path).unwrap();
    let result = repo.checkout_for_check(repo.baseline(), |root| {
        std::fs::write(root.join("unexpected"), "generated by check").unwrap();
        true
    });
    assert!(matches!(result, Err(branchraft_git::Error::Dirty)));
    assert!(
        std::fs::read_dir(path.join("planning-trees"))
            .unwrap()
            .any(|entry| entry.unwrap().path().join("unexpected").exists())
    );
}
#[test]
fn unrelated_approved_memory_does_not_let_a_client_reuse_older_evidence() {
    let root = tempfile::tempdir().unwrap();
    let path = root_path(&root);
    let mut c = prepared(&path);
    let q = c
        .store
        .delivery_proof(c.repo.project(), None)
        .unwrap()
        .unwrap()
        .proof;
    let draft = Draft {
        name: "shipping.note".into(),
        kind: Kind::Convention,
        paths: vec!["src/cart.ts".into()],
        content: "Use cents".into(),
        symbol: None,
        check: None,
        expires_at: None,
        replaces: None,
    };
    c.host(
        &key("suggest"),
        PlanAction::Suggest {
            task: "cart".to_owned().try_into().unwrap(),
            draft: Box::new(draft),
        },
    )
    .unwrap();
    c.host(
        &key("accept"),
        PlanAction::Decide {
            name: "shipping.note".into(),
            revision: branchraft_domain::Revision::FIRST,
            verdict: Verdict::Approve,
        },
    )
    .unwrap();
    assert!(
        c.host(
            &key("old"),
            PlanAction::Delivery {
                command: DeliveryAction::Promote {
                    candidate: q.candidate,
                    digest: q.digest
                }
            }
        )
        .is_err()
    );
}
