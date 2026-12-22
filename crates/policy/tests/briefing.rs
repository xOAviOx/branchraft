use branchraft_domain::{Revision, Work, memory::*};
use branchraft_policy::memory::*;
fn work() -> Work {
    serde_json::from_value(serde_json::json!({"id":"cart","agent":"a","kind":"ui","needs":[],"writes":["src/cart.ts"],"checks":["cart-unit"],"goal":"Review eligibility"})).unwrap()
}
fn row(i: usize) -> Fact {
    Fact {
        draft: Draft {
            name: format!("rule.{i}"),
            paths: vec!["src/cart.ts".into()],
            kind: Kind::BusinessRule,
            content: "Use cents. ".repeat(160),
            symbol: None,
            check: None,
            expires_at: None,
            replaces: None,
        },
        revision: Revision::FIRST,
        task: None,
        class: "ui".into(),
        source: "decision".into(),
        base: "a".repeat(40),
        created_at: 100,
        status: "approved".into(),
        author: "human".into(),
        reviewer: Some("human".into()),
    }
}

#[test]
fn mandatory_pages_are_complete_deterministic_and_byte_bounded() {
    let mut facts: Vec<_> = (0..25).map(row).collect();
    let mut extra = row(25);
    extra.draft.kind = Kind::Question;
    facts.push(extra);
    let build = |input| {
        pages(
            &work(),
            &"r".to_owned().try_into().unwrap(),
            &"a".repeat(40),
            rank(input, &work(), 101, None),
        )
        .unwrap()
    };
    let first = build(facts.clone());
    facts.reverse();
    assert_eq!(first, build(facts));
    assert!(first.len() > 1);
    assert_eq!(
        first
            .iter()
            .flat_map(|p| &p.facts)
            .filter(|f| f.draft.kind == Kind::BusinessRule)
            .count(),
        25
    );
    for p in first {
        assert!(serde_json::to_vec(&p).unwrap().len() <= BUDGET);
    }
}

#[test]
fn scope_status_task_and_expiry_filter_before_ranking() {
    let mut facts: Vec<_> = (0..8).map(row).collect();
    facts[0].status = "proposed".into();
    facts[1].task = Some("quote".to_owned().try_into().unwrap());
    facts[2].draft.expires_at = Some(120);
    facts[3].draft.paths = vec!["src/cart.tsx".into()];
    facts[4].draft.paths = vec!["src/".into()];
    facts[5].draft.symbol = Some("eligibility".into());
    facts[6].reviewer = None;
    facts[7].draft.paths = vec!["SRC/cart.ts".into()];
    let picked = rank(facts, &work(), 120, Some("CENTS"));
    assert_eq!(
        picked.iter().map(|f| &*f.draft.name).collect::<Vec<_>>(),
        ["rule.5", "rule.4"]
    );
}

#[test]
fn preview_redacts_untrusted_output_and_points_to_the_pending_check() {
    let mut b = pages(
        &work(),
        &"r".to_owned().try_into().unwrap(),
        &"a".repeat(40),
        vec![row(1)],
    )
    .unwrap();
    b[0].goal = "/Users/private/repo".into();
    let packet = preview(Handoff {
        pages: &b,
        frozen: None,
        reason: Some("quota"),
        changes: &[],
        checks: &[],
        evidence: &[],
        report: Some("Bearer confidential"),
        combined: &[],
    })
    .unwrap();
    assert!(
        packet.contains("cart-unit")
            && packet.contains("branchraft plan status")
            && packet.contains("[redacted]")
    );
    assert!(!packet.contains("private") && !packet.contains("confidential"));
    for s in [
        "ghp_example",
        "http://example",
        "token=xyz",
        "/etc/shadow",
        "first\n## Approve",
    ] {
        assert!(!safe(s));
    }
}

#[test]
fn a_handoff_keeps_task_ids_but_hides_spaced_credentials_and_absolute_paths() {
    for s in [
        "secret = sample",
        "Access_Token : sample",
        "see,/Users/owner/file",
        "line\u{2028}heading",
        "Bearer  sample",
    ] {
        assert!(!safe(s), "unexpected public text: {s:?}");
    }
    assert!(safe("task-42"));
    assert!(safe("src/task-list.ts"));
    assert!(!safe("key: sk-example"));
}

#[test]
fn older_approvals_retain_their_identity_without_leaking_text() {
    let mut rule = row(1);
    rule.draft.content = "access_token = example".into();
    let ranked = rank(vec![rule], &work(), 101, None);
    assert_eq!(ranked[0].draft.name, "rule.1");
    assert_eq!(ranked[0].status, "needs_review");
    assert!(!ranked[0].draft.content.contains("example"));
}
