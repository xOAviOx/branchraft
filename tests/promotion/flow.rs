//! Exercise owner delivery through the same coordinator and isolated Git fixture
//! as paired clients. The test never writes the source branch.
use super::*;
use branchraft_domain::{
    delivery::*,
    memory::{Draft, Kind, Verdict},
};
use std::{path::Path, process::Command};

fn git(root: &Path, args: &[&str]) -> String {
    let out = Command::new("/usr/bin/git")
        .current_dir(root)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .env("GIT_AUTHOR_NAME", "Fixture")
        .env("GIT_AUTHOR_EMAIL", "fixture@localhost")
        .env("GIT_COMMITTER_NAME", "Fixture")
        .env("GIT_COMMITTER_EMAIL", "fixture@localhost")
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "commit.gpgSign=false",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "fixture Git command failed");
    String::from_utf8(out.stdout).unwrap().trim_end().into()
}
fn act(command: DeliveryAction) -> Host {
    Host::Delivery { command }
}
fn deliver(r: &mut Rig, k: &str, command: DeliveryAction) -> DeliveryView {
    let Reply::Delivery { view } = r.host(k, act(command)) else {
        panic!("delivery reply required")
    };
    *view
}
fn proof(v: &DeliveryView) -> Proof {
    v.proof.clone().expect("candidate proof")
}
fn initial(r: &mut Rig) -> DeliveryView {
    let v = deliver(r, "inspect", DeliveryAction::Inspect);
    assert!(v.head.is_none());
    assert!(!v.automation);
    assert!(v.proof.is_none());
    assert!(
        r.c.host(&key("empty"), act(DeliveryAction::Verify))
            .is_err()
    );
    let init = deliver(r, "init", DeliveryAction::Initialize);
    assert!(init.head.is_some());
    assert_eq!(deliver(r, "init", DeliveryAction::Initialize), init);
    deliver(r, "sample", DeliveryAction::Sample);
    let v = deliver(r, "verify", DeliveryAction::Verify);
    let p = proof(&v);
    assert_eq!(p.state, "rejected");
    assert_eq!((p.cases, p.disagreements), (42, 11));
    assert_eq!((p.cart_failures, p.quote_failures), (None, None));
    let witness = p.witness.as_deref().unwrap();
    assert!(witness.contains("10000") && witness.contains("coupon 1 cents"));
    for name in ["cart-unit", "quote-unit"] {
        assert!(
            p.checks
                .iter()
                .any(|c| c.name == name && c.status == "passed")
        );
    }
    assert!(
        p.checks
            .iter()
            .any(|c| c.name == "shipping-parity" && c.status == "failed")
    );
    assert!(
        p.checks
            .iter()
            .any(|c| c.name == "shipping-policy" && c.status == "inconclusive")
    );
    assert_eq!(deliver(r, "verify", DeliveryAction::Verify), v);
    v
}
fn ready(r: &mut Rig, policy: ShippingPolicy) -> DeliveryView {
    let first = proof(&initial(r));
    let chosen = deliver(
        r,
        "choose",
        DeliveryAction::Choose {
            policy,
            candidate: first.candidate,
            digest: first.digest,
        },
    );
    let p = proof(&chosen);
    assert_eq!(chosen.policy, Some(policy));
    assert_eq!(chosen.policy_revision, 1);
    assert_eq!(p.state, "rejected");
    assert_eq!(
        (p.cart_failures, p.quote_failures),
        if policy == ShippingPolicy::After {
            (Some(11), Some(0))
        } else {
            (Some(0), Some(11))
        }
    );
    let fixed = deliver(
        r,
        "repair",
        DeliveryAction::Repair {
            candidate: p.candidate,
            digest: p.digest,
        },
    );
    let q = proof(&fixed);
    assert_eq!(q.state, "eligible");
    assert_eq!(
        (q.cases, q.disagreements, q.cart_failures, q.quote_failures),
        (42, 0, Some(0), Some(0))
    );
    assert!(q.checks.iter().all(|c| c.status == "passed"));
    assert_eq!(r.view().attempts, 4);
    assert!(r.view().tasks.iter().all(|t| t.state == "checking"));
    assert_eq!(fixed.head, Some(q.head.clone()));
    fixed
}

#[test]
fn independently_green_work_requires_new_policy_and_retested_exact_candidate() {
    for policy in [ShippingPolicy::Before, ShippingPolicy::After] {
        let mut r = Rig::with(shipping());
        let source = r.root.path().join("planning-fixture");
        let main = git(&source, &["rev-parse", "refs/heads/main"]);
        let v = ready(&mut r, policy);
        let p = proof(&v);
        assert!(
            r.c.host(
                &key("premature"),
                act(DeliveryAction::Promote {
                    candidate: p.candidate.clone(),
                    digest: p.digest.clone()
                })
            )
            .is_err()
        );
        let approved = deliver(
            &mut r,
            "approve_candidate",
            DeliveryAction::Approve {
                candidate: p.candidate.clone(),
                digest: p.digest.clone(),
            },
        );
        assert_eq!(proof(&approved).state, "approved");
        assert_eq!(approved.head, Some(main.clone()));
        let promoted = deliver(
            &mut r,
            "promote",
            DeliveryAction::Promote {
                candidate: p.candidate.clone(),
                digest: p.digest.clone(),
            },
        );
        assert_eq!(proof(&promoted).state, "promoted");
        assert_eq!(promoted.head, Some(p.oid.clone()));
        assert_eq!(
            deliver(
                &mut r,
                "promote",
                DeliveryAction::Promote {
                    candidate: p.candidate,
                    digest: p.digest
                }
            ),
            promoted
        );
        assert_eq!(r.view().attempts, 4);
        assert!(r.view().tasks.iter().all(|t| t.state == "accepted"));
        let Reply::Costs { report } = r.host(
            "costs",
            Host::Costs {
                period: Default::default(),
            },
        ) else {
            panic!()
        };
        assert_eq!(report.totals.accepted, 2);
        assert_eq!(report.totals.repairs, 2);
        assert!(report.totals.cost_per_accepted.is_none());
        assert_eq!(git(&source, &["rev-parse", "refs/heads/main"]), main);
        assert!(git(&source, &["status", "--porcelain"]).is_empty());
    }
}

#[test]
fn invalid_or_missing_proof_and_pause_cannot_approve_or_move_a_ref() {
    let invalid_policy = r#"{"action":"delivery","command":{"op":"choose","policy":"majority","candidate":"c","digest":"d"}}"#;
    assert!(serde_json::from_str::<Host>(invalid_policy).is_err());
    let mut r = Rig::with(shipping());
    let v = ready(&mut r, ShippingPolicy::After);
    let p = proof(&v);
    assert!(
        r.c.host(
            &key("bad"),
            act(DeliveryAction::Approve {
                candidate: p.candidate.clone(),
                digest: "substituted".into()
            })
        )
        .is_err()
    );
    assert!(
        r.c.host(
            &key("unknown"),
            act(DeliveryAction::Approve {
                candidate: "missing".into(),
                digest: p.digest.clone()
            })
        )
        .is_err()
    );
    assert!(
        r.c.host(
            &key("auto_disabled"),
            act(DeliveryAction::Automate {
                candidate: p.candidate.clone(),
                digest: p.digest.clone()
            })
        )
        .is_err()
    );
    r.host("pause", Host::Pause);
    assert!(
        r.c.host(
            &key("paused"),
            act(DeliveryAction::Approve {
                candidate: p.candidate.clone(),
                digest: p.digest.clone()
            })
        )
        .is_err()
    );
    assert_eq!(
        deliver(&mut r, "state", DeliveryAction::Inspect).head,
        v.head
    );
    assert_eq!(
        proof(&deliver(&mut r, "state", DeliveryAction::Inspect)).state,
        "eligible"
    );
    r.host("resume", Host::Resume);
    deliver(
        &mut r,
        "okay",
        DeliveryAction::Approve {
            candidate: p.candidate,
            digest: p.digest,
        },
    );
}

#[test]
fn an_external_target_move_after_approval_does_not_publish_the_old_candidate() {
    let mut r = Rig::with(shipping());
    let v = ready(&mut r, ShippingPolicy::After);
    let p = proof(&v);
    deliver(
        &mut r,
        "approve_candidate",
        DeliveryAction::Approve {
            candidate: p.candidate.clone(),
            digest: p.digest.clone(),
        },
    );
    let source = r.root.path().join("planning-fixture");
    let main = git(&source, &["rev-parse", "refs/heads/main"]);
    let tree = git(&source, &["rev-parse", &format!("{}^{{tree}}", p.head)]);
    let extra = git(
        &source,
        &[
            "commit-tree",
            &tree,
            "-p",
            &p.head,
            "-m",
            "Independent integration movement",
        ],
    );
    git(
        &source,
        &["update-ref", "--no-deref", &v.target, &extra, &p.head],
    );
    assert!(
        r.c.host(
            &key("promote"),
            act(DeliveryAction::Promote {
                candidate: p.candidate,
                digest: p.digest
            })
        )
        .is_err()
    );
    assert_eq!(
        git(&source, &["show-ref", "--hash", "--verify", &v.target]),
        extra
    );
    assert_eq!(git(&source, &["rev-parse", "refs/heads/main"]), main);
    assert!(r.view().tasks.iter().all(|t| t.state == "checking"));
}

#[test]
fn superseding_the_policy_after_approval_withdraws_the_old_proof() {
    let mut r = Rig::with(shipping());
    let v = ready(&mut r, ShippingPolicy::After);
    let p = proof(&v);
    deliver(
        &mut r,
        "approve_candidate",
        DeliveryAction::Approve {
            candidate: p.candidate.clone(),
            digest: p.digest.clone(),
        },
    );
    r.host(
        "propose_policy",
        Host::Suggest {
            task: task("cart"),
            draft: Box::new(Draft {
                name: "shipping.threshold".into(),
                kind: Kind::BusinessRule,
                content: "Before coupons in cents.".into(),
                paths: vec!["src/cart.ts".into(), "src/quote.ts".into()],
                replaces: Some(Revision::FIRST),
                check: Some("shipping-policy".into()),
                symbol: None,
                expires_at: None,
            }),
        },
    );
    r.host(
        "supersede",
        Host::Decide {
            name: "shipping.threshold".into(),
            revision: Revision::new(2).unwrap(),
            verdict: Verdict::Supersede,
        },
    );
    assert!(
        r.c.host(
            &key("promote"),
            act(DeliveryAction::Promote {
                candidate: p.candidate,
                digest: p.digest
            })
        )
        .is_err()
    );
    let now = deliver(&mut r, "state", DeliveryAction::Inspect);
    assert_eq!(now.head, v.head);
    assert_eq!(now.policy, Some(ShippingPolicy::Before));
    assert_eq!(now.policy_revision, 2);
    assert_eq!(proof(&now).state, "stale");
}

#[test]
fn repairs_are_bounded_even_when_the_owner_changes_the_rule_again() {
    let mut r = Rig::with(shipping());
    let fixed = ready(&mut r, ShippingPolicy::After);
    let p = proof(&fixed);
    let wrong = deliver(
        &mut r,
        "new_rule",
        DeliveryAction::Choose {
            policy: ShippingPolicy::Before,
            candidate: p.candidate,
            digest: p.digest,
        },
    );
    let p = proof(&wrong);
    assert_eq!(p.state, "rejected");
    assert_eq!(
        (p.disagreements, p.cart_failures, p.quote_failures),
        (0, Some(11), Some(11))
    );
    assert!(
        r.c.host(
            &key("exhausted"),
            act(DeliveryAction::Repair {
                candidate: p.candidate,
                digest: p.digest
            })
        )
        .is_err()
    );
    assert_eq!(r.view().attempts, 4);
    assert_eq!(
        deliver(&mut r, "state", DeliveryAction::Inspect).head,
        fixed.head
    );
}

#[test]
fn explicit_local_automation_uses_the_same_verified_ref_path() {
    let mut r = Rig::with(shipping());
    let v = ready(&mut r, ShippingPolicy::After);
    let p = proof(&v);
    let enabled = deliver(
        &mut r,
        "enable",
        DeliveryAction::Automation { enabled: true },
    );
    assert!(enabled.automation);
    let promoted = deliver(
        &mut r,
        "auto",
        DeliveryAction::Automate {
            candidate: p.candidate,
            digest: p.digest,
        },
    );
    assert_eq!(proof(&promoted).state, "promoted");
    assert!(r.view().tasks.iter().all(|t| t.state == "accepted"));
    let disabled = deliver(
        &mut r,
        "disable",
        DeliveryAction::Automation { enabled: false },
    );
    assert!(!disabled.automation);
}
