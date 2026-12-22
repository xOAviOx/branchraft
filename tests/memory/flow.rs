//! Reuse the BR-07 disposable fixture, grants and checked Git admission path.
use super::*;
use branchraft_domain::memory::{Briefing, Draft, Verdict};
use branchraft_providers::{Profile, Provider};
use branchraft_runtime::{Key, Mode, Outcome, Runtime};
use std::time::Duration;

fn draft() -> Draft {
    serde_json::from_str(include_str!("../../fixtures/plans/shipping-rule.json")).unwrap()
}
fn propose(d: Draft) -> Host {
    Host::Suggest {
        task: task("cart"),
        draft: Box::new(d),
    }
}
fn decide(name: &str, n: u32, verdict: Verdict) -> Host {
    Host::Decide {
        name: name.into(),
        revision: Revision::new(n).unwrap(),
        verdict,
    }
}
fn page(r: &mut Rig, g: &Grant, n: u16) -> Briefing {
    let Reply::Briefing { briefing } = r.c.tool(g, Tool::ReadBriefing { page: n }).unwrap() else {
        panic!()
    };
    *briefing
}
fn ack(b: &Briefing, k: &str) -> Tool {
    Tool::AckBriefing {
        page: b.page,
        digest: b.digest.clone(),
        key: key(k),
    }
}
fn report() -> Tool {
    Tool::ReportResult {
        summary: "Computed total".into(),
        evidence: vec!["case7".into()],
        key: key("report"),
    }
}

fn feed(profile: Provider, name: &str, b: &Briefing) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let path = root.join(name);
    fs::write(&path, include_bytes!("../../fixtures/providers/shim.sh")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    let work = root.join("work");
    fs::create_dir(&work).unwrap();
    let adapter = Profile::enabled_shim(profile, &path)
        .unwrap()
        .prompt(&serde_json::to_string(b).unwrap())
        .unwrap();
    let mut rt = Runtime::default();
    let job = Key {
        project: "synthetic".to_string().try_into().unwrap(),
        run: b.run.clone(),
        generation: branchraft_domain::Generation::FIRST,
    };
    let session = rt.spawn(job, &work, &adapter, Mode::Managed).unwrap();
    assert_eq!(
        session.wait(Duration::from_secs(6)).unwrap().outcome,
        Outcome::Reported
    );
}

#[test]
fn both_provider_shims_read_the_same_revision_and_a_change_fences_results() {
    let mut r = Rig::with(shipping());
    r.host("draft1", propose(draft()));
    r.host("yes", decide("shipping.threshold", 1, Verdict::Approve));
    r.start("first", "cart");
    r.start("second", "quote");
    let a = r.grant("cart", false);
    let b = r.grant("quote", false);
    let reader = r.grant("cart", true);
    let first = page(&mut r, &a, 1);
    let other = page(&mut r, &b, 1);
    assert_eq!(first.facts, other.facts);
    assert_eq!(first.facts[0].revision, Revision::FIRST);
    assert_ne!(first.digest, other.digest);
    feed(Provider::Codex, "codex", &first);
    feed(Provider::Claude, "claude", &other);
    assert!(r.c.tool(&reader, ack(&first, "fake")).is_err());
    assert!(r.c.tool(&b, ack(&first, "wrong")).is_err());
    assert!(r.c.tool(&a, report()).is_err());
    r.c.tool(&a, ack(&first, "seen")).unwrap();
    let mut next = draft();
    next.content = "Before coupons in cents.".into();
    next.replaces = Some(Revision::FIRST);
    r.host("draft2", propose(next));
    assert!(page(&mut r, &a, 1).acknowledged);
    assert!(
        r.c.host(
            &key("bad"),
            decide("shipping.threshold", 2, Verdict::Approve)
        )
        .is_err()
    );
    r.host("yes2", decide("shipping.threshold", 2, Verdict::Supersede));
    assert!(r.c.tool(&a, ack(&first, "late")).is_err());
    assert!(r.c.tool(&a, report()).is_err());
    let current = page(&mut r, &a, 1);
    assert!(current.stale);
    assert_eq!(current.facts, page(&mut r, &b, 1).facts);
    assert_eq!(current.facts[0].revision.get(), 2);
    r.c.tool(&a, ack(&current, "seen2")).unwrap();
    assert!(!page(&mut r, &a, 1).stale);
    r.c.tool(&a, report()).unwrap();
    let mut unrelated = Rig::with(shipping());
    unrelated.start("first", "cart");
    let other = unrelated.grant("cart", true);
    assert!(page(&mut unrelated, &other, 1).facts.is_empty());
}

#[test]
fn an_agent_suggestion_needs_review_and_remains_task_private() {
    let mut r = Rig::with(shipping());
    r.start("first", "cart");
    r.start("second", "quote");
    let a = r.grant("cart", false);
    let b = r.grant("quote", true);
    let note = |s: &str| Tool::ProposeMemory {
        content: s.into(),
        key: key("note"),
    };
    assert!(r.c.tool(&a, note("read /Users/me/hidden")).is_err());
    r.c.tool(&a, note("Totals use cents")).unwrap();
    let search = Tool::SearchMemory {
        query: "CENTS".into(),
    };
    assert_eq!(
        r.c.tool(&a, search.clone()).unwrap(),
        Reply::Memory { facts: vec![] }
    );
    let Reply::Review { revisions } = r.host("inspect", Host::ReviewMemory { offset: 0 }) else {
        panic!()
    };
    assert_eq!(revisions[0].author, "cart");
    r.host(
        "allow",
        decide(&revisions[0].draft.name, 1, Verdict::Approve),
    );
    assert!(matches!(r.c.tool(&a,search.clone()),Ok(Reply::Memory{facts}) if facts.len()==1));
    assert_eq!(
        r.c.tool(&b, search).unwrap(),
        Reply::Memory { facts: vec![] }
    );
}

#[test]
fn all_required_pages_must_be_acknowledged() {
    let mut r = Rig::with(shipping());
    for n in 0..12 {
        let mut d = draft();
        d.name = format!("rule.{n}");
        d.content = "A constrained rule. ".repeat(95);
        let yes = decide(&d.name, 1, Verdict::Approve);
        r.host(&format!("p{n}"), propose(d));
        r.host(&format!("ok{n}"), yes);
    }
    r.start("first", "cart");
    let a = r.grant("cart", false);
    let count = page(&mut r, &a, 1).pages;
    assert!(count > 1);
    for n in 1..=count {
        assert!(r.c.tool(&a, report()).is_err());
        let next = page(&mut r, &a, n);
        r.c.tool(&a, ack(&next, &format!("a{n}"))).unwrap();
    }
    r.c.tool(&a, report()).unwrap();
}

#[test]
fn preserved_quota_handoff_uses_exact_frozen_files_after_restart() {
    let mut r = Rig::with(shipping());
    r.start("first", "cart");
    let a = r.grant("cart", false);
    let root = r.root.path().canonicalize().unwrap();
    let path = fs::read_dir(root.join("planning-trees"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path()
        .join("src");
    fs::create_dir_all(&path).unwrap();
    fs::write(path.join("cart.ts"), "// private payload\n").unwrap();
    r.c.tool(
        &a,
        Tool::ReportResult {
            summary: "read /Users/me/project for details".into(),
            evidence: vec!["case7".into()],
            key: key("report"),
        },
    )
    .unwrap();
    r.c.tool(&a, Tool::Quota { key: key("quota") }).unwrap();
    r.host("freeze", Host::Freeze { task: task("cart") });
    fs::write(path.join("extra.ts"), "later edit").unwrap();
    drop(r.c);
    let store = Store::open(root.join("state")).unwrap();
    let mut reviewer = Coordinator::open(store, &root, Tickets::default()).unwrap();
    let Reply::Handoff { markdown } = reviewer
        .host(&key("local"), Host::Handoff { task: task("cart") })
        .unwrap()
    else {
        panic!()
    };
    for expected in [
        "Task cart",
        "Run r_",
        "Changed src/cart.ts",
        "quota",
        "case7",
        "[redacted]",
        "cart-unit pending",
        "branchraft plan status",
    ] {
        assert!(markdown.contains(expected), "{markdown}");
    }
    for hidden in ["extra.ts", "private payload", "/Users/"] {
        assert!(!markdown.contains(hidden));
    }
    let Reply::Queue { view } = reviewer.host(&key("view"), Host::Status).unwrap() else {
        panic!()
    };
    assert!(view.paused);
    assert_eq!(view.attempts, 1);
}

#[test]
fn expiry_withdraws_a_rule_and_reopens_the_acknowledgement_gate() {
    let mut r = Rig::with(shipping());
    let mut d = draft();
    let now = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as u32
    };
    let expiry = now() + 4;
    d.expires_at = Some(expiry);
    r.host("timebox", propose(d));
    r.host("allow", decide("shipping.threshold", 1, Verdict::Approve));
    r.start("first", "cart");
    let a = r.grant("cart", false);
    let before = page(&mut r, &a, 1);
    assert_eq!(before.facts.len(), 1);
    r.c.tool(&a, ack(&before, "read")).unwrap();
    while now() < expiry {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(
        r.c.tool(&a, Tool::Heartbeat {}).unwrap(),
        Reply::Changed {
            receipt: "briefing_required".into()
        }
    );
    let after = page(&mut r, &a, 1);
    assert!(after.stale && after.facts.is_empty());
    assert!(r.c.tool(&a, report()).is_err());
    r.c.tool(&a, ack(&after, "again")).unwrap();
    r.c.tool(&a, report()).unwrap();
    let Reply::Review { revisions } = r.host("inspect", Host::ReviewMemory { offset: 0 }) else {
        panic!()
    };
    assert_eq!(revisions[0].status, "expired");
}
