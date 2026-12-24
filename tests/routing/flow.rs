use super::*;
use branchraft_domain::accounting::*;

fn set(t: &str, pin: &str, cap: &str) -> Host {
    Host::Configure {
        task: task(t),
        preference: Box::new(Preference {
            pin: Some(pin.to_owned().try_into().unwrap()),
            cap_usd_micros: Some(cap.to_owned().try_into().unwrap()),
            ..Default::default()
        }),
    }
}
fn preview(r: &mut Rig, t: &str) -> Decision {
    let Reply::Route { decision } = r.host(
        "check",
        Host::Route {
            task: task(t),
            preference: None,
        },
    ) else {
        panic!()
    };
    *decision
}
fn costs(r: &mut Rig) -> Report {
    let Reply::Costs { report } = r.host(
        "check",
        Host::Costs {
            period: Interval::default(),
        },
    ) else {
        panic!()
    };
    *report
}

#[test]
fn budget_holds_never_consume_claims_or_block_an_independent_task() {
    let mut r = Rig::with(shipping());
    r.host("cap", set("cart", "U", "10000"));
    r.host("cap", set("cart", "U", "10000"));
    let d = preview(&mut r, "cart");
    assert_eq!(d.selection, Selection::OverrideIneligible);
    assert!(
        d.excluded
            .iter()
            .any(|e| e.profile.as_str() == "U" && e.reason == Reason::UnknownPrice)
    );
    assert_eq!(r.view().tasks[0].reason.as_deref(), Some("route_held"));
    r.start("one", "quote");
    assert!(matches!(
        r.c.host(&key("two"), Host::Dispatch),
        Err(Error::RouteHeld)
    ));
    assert_eq!(r.view().attempts, 1);
    assert_eq!(costs(&mut r).attempts.len(), 1);
    r.host("raise", set("cart", "A", "10000"));
    let before = preview(&mut r, "cart");
    assert_eq!(before.selection, Selection::Pinned);
    assert_eq!(before.ranked[0].profile.id.as_str(), "B");
    r.start("two", "cart");
    r.start("two", "cart");
    assert!(matches!(
        r.c.host(&key("retcon"), set("cart", "B", "1000")),
        Err(Error::Denied)
    ));
    let report = costs(&mut r);
    assert_eq!(report.totals.attempts, 2);
    let cart = &report.attempts[1];
    assert_eq!(cart.human_decisions, 2);
    assert_eq!(cart.profile.as_str(), "A");
    assert!(cart.usage.estimate_usd_micros.is_none());
    assert_eq!(
        r.host(
            "read",
            Host::RouteReceipt {
                run: cart.run.clone()
            }
        ),
        Reply::Route {
            decision: Box::new(before)
        }
    );
}

#[test]
fn quota_pauses_then_excludes_the_profile_without_crediting_a_freeze() {
    let mut r = Rig::with(shipping());
    r.start("one", "cart");
    let g = r.grant("cart", false);
    r.c.tool(&g, Tool::Quota { key: key("limit") }).unwrap();
    assert!(r.view().paused);
    r.host("preserve", Host::Freeze { task: task("cart") });
    let d = preview(&mut r, "quote");
    assert!(
        d.excluded
            .iter()
            .any(|e| e.profile.as_str() == "B" && e.reason == Reason::Quota)
    );
    r.host("resume", Host::Resume);
    r.start("two", "quote");
    r.host(
        "freeze",
        Host::Freeze {
            task: task("quote"),
        },
    );
    let report = costs(&mut r);
    assert_eq!(report.attempts[0].outcome, Outcome::Quota);
    assert!(report.attempts[0].usage.incomplete);
    assert_ne!(report.attempts[1].profile, report.attempts[0].profile);
    assert_eq!(report.attempts[1].outcome, Outcome::Frozen);
    assert_eq!(report.totals.accepted, 0);
    assert!(report.totals.spend.actual.is_none());
    assert!(report.totals.cost_per_accepted.is_none());
}

#[test]
fn corrections_are_append_only_and_bound_to_the_same_project_run_and_currency() {
    let mut r = Rig::with(shipping());
    r.start("start", "cart");
    let mut c:Charge=serde_json::from_str(r#"{"source":"manual","reference":"one","amountMicros":"150","currency":"USD","run":null,"corrects":null}"#).unwrap();
    let bill = |c: &Charge| Host::Charge {
        charge: Box::new(c.clone()),
    };
    r.host("account", bill(&c));
    c.run = Some("missing".to_owned().try_into().unwrap());
    c.reference = "two".to_owned().try_into().unwrap();
    assert!(matches!(
        r.c.host(&key("bad"), bill(&c)),
        Err(Error::Missing)
    ));
    c.run = Some(costs(&mut r).attempts[0].run.clone());
    r.host("invoice", bill(&c));
    r.host("duplicate", bill(&c));
    c.amount_micros = "90".to_owned().try_into().unwrap();
    assert!(matches!(
        r.c.host(&key("reuse"), bill(&c)),
        Err(Error::KeyConflict)
    ));
    c.corrects = Some(c.reference.clone());
    c.reference = "three".to_owned().try_into().unwrap();
    c.currency = "EUR".to_owned().try_into().unwrap();
    assert!(matches!(
        r.c.host(&key("currency"), bill(&c)),
        Err(Error::Invalid)
    ));
    c.currency = "USD".to_owned().try_into().unwrap();
    r.host("correction", bill(&c));
    c.reference = "four".to_owned().try_into().unwrap();
    assert!(matches!(
        r.c.host(&key("fork"), bill(&c)),
        Err(Error::Invalid)
    ));
    let report = costs(&mut r);
    assert_eq!(report.charges.len(), 3);
    assert_eq!(report.unallocated[0].micros.get(), 150);
    assert_eq!(report.totals.spend.actual.unwrap().micros.get(), 90);
    assert_eq!(report.totals.spend.partial, 1);
    assert_eq!(report.totals.accepted, 0);
    assert!(matches!(
        r.c.host(
            &key("time"),
            Host::Costs {
                period: Interval {
                    from: 10,
                    until: 10
                }
            }
        ),
        Err(Error::Invalid)
    ));
}
