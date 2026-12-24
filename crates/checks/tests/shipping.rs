use branchraft_checks::{Evidence, Status, evaluate, registry_digest, source};
use std::{fs, os::unix::fs::symlink, path::Path};
use tempfile::TempDir;

fn fixture(cart: &str, quote: &str) -> TempDir {
    let d = tempfile::tempdir().unwrap();
    fs::create_dir(d.path().join("src")).unwrap();
    for (surface, mode) in [("cart", cart), ("quote", quote)] {
        if mode != "absent" {
            fs::write(
                d.path().join(format!("src/{surface}.ts")),
                source(surface, mode).unwrap(),
            )
            .unwrap();
        }
    }
    d
}
fn check(root: &Path, ids: &[&str], policy: Option<&str>) -> Evidence {
    evaluate(
        root,
        &ids.iter().map(|v| (*v).to_string()).collect::<Vec<_>>(),
        policy,
    )
}
#[test]
fn both_units_are_green_alone_and_disagree_when_combined() {
    for (id, cart, quote) in [
        ("cart-unit", "before", "absent"),
        ("quote-unit", "absent", "after"),
    ] {
        let d = fixture(cart, quote);
        let result = check(d.path(), &[id], None);
        assert!(result.passed(), "{result:?}");
        assert_eq!(result.registry, registry_digest());
        assert!(result.probe.is_none());
    }
    let d = fixture("before", "after");
    let result = check(d.path(), &["shipping-parity", "shipping-policy"], None);
    assert_eq!(result.status(), Status::Failed, "{result:?}");
    assert_eq!(result.checks[0].status, Status::Failed);
    assert_eq!(result.checks[1].status, Status::Inconclusive);
    let probe = result.probe.as_ref().unwrap();
    assert_eq!(probe.cases, 42);
    assert_eq!(probe.disagreements, 11);
    assert_eq!((probe.cart_failures, probe.quote_failures), (None, None));
    let first = probe.first.as_ref().unwrap();
    assert_eq!(
        (
            first.subtotal,
            first.coupon,
            first.unlocked,
            first.shipping_cents
        ),
        (10000, 1, true, 800)
    );
    assert_eq!(first.expected, None);
    assert_eq!(probe.shrunk.as_ref(), Some(first));
    assert!(probe.shrink_path.len() > 1);
    assert_eq!(probe.reproductions, 2);
    assert_eq!(probe.generated, 32);
    assert!(
        probe.boundary.iter().any(|b| b.subtotal == 11000
            && b.coupon == 1500
            && b.unlocked
            && b.shipping_cents == 800)
    );
    let replay = check(d.path(), &["shipping-parity"], None);
    assert_eq!(result.probe, replay.probe);
    assert_eq!(result.checks[0].digest, replay.checks[0].digest);
    let copy: Evidence = serde_json::from_slice(&serde_json::to_vec(&result).unwrap()).unwrap();
    assert_eq!(copy, result);
}

#[test]
fn fixed_grid_separates_agreement_from_policy_conformance() {
    for (cart, quote, policy, mismatch, cart_bad, quote_bad) in [
        ("before", "after", "before", 11, 0, 11),
        ("before", "after", "after", 11, 11, 0),
        ("after", "after", "after", 0, 0, 0),
        ("after", "after", "before", 0, 11, 11),
        ("before", "before", "before", 0, 0, 0),
    ] {
        let d = fixture(cart, quote);
        let report = check(
            d.path(),
            &["shipping-parity", "shipping-policy"],
            Some(policy),
        );
        assert_eq!(
            report.checks[0].status == Status::Passed,
            mismatch == 0,
            "{report:?}"
        );
        assert_eq!(
            report.checks[1].status == Status::Passed,
            cart_bad + quote_bad == 0
        );
        assert_eq!(report.passed(), mismatch + cart_bad + quote_bad == 0);
        let p = report.probe.unwrap();
        assert_eq!(
            (p.cases, p.disagreements, p.cart_failures, p.quote_failures),
            (42, mismatch, Some(cart_bad), Some(quote_bad))
        );
        assert_eq!(p.first_policy.is_some(), cart_bad + quote_bad > 0);
    }
    let d = fixture("after", "after");
    let held = check(d.path(), &["fixture-combined"], None);
    assert_eq!(held.status(), Status::Inconclusive);
    let allowed = check(d.path(), &["fixture-combined"], Some("after"));
    assert!(allowed.passed());
    assert_ne!(held.checks[0].digest, allowed.checks[0].digest);
}

#[test]
fn unsafe_unknown_or_missing_inputs_block_without_leaking_their_values() {
    let d = fixture("before", "after");
    let secret = "FAKE_PRIVATE_MARKER";
    for (ids, policy) in [
        (vec![], None),
        (vec!["cart-unit", "cart-unit"], None),
        (vec![secret], None),
        (vec!["shipping-policy"], Some(secret)),
    ] {
        let e = check(d.path(), &ids, policy);
        assert_eq!(e.status(), Status::Inconclusive);
        assert!(!serde_json::to_string(&e).unwrap().contains(secret));
    }
    let file = d.path().join("src/cart.ts");
    fs::write(&file, format!("throw Error('{secret}');")).unwrap();
    let blocked = || {
        let e = check(d.path(), &["cart-unit"], None);
        assert_eq!(e.status(), Status::Inconclusive);
        assert!(!serde_json::to_string(&e).unwrap().contains(secret));
    };
    blocked();
    fs::remove_file(&file).unwrap();
    blocked();
    symlink(d.path().join("src/quote.ts"), &file).unwrap();
    blocked();
    let other = fixture("before", "after");
    let alias = tempfile::tempdir().unwrap();
    symlink(other.path().join("src"), alias.path().join("src")).unwrap();
    assert_eq!(
        check(alias.path(), &["cart-unit"], None).status(),
        Status::Inconclusive
    );
    fs::remove_file(&file).unwrap();
    fs::hard_link(other.path().join("src/cart.ts"), &file).unwrap();
    blocked();
}
