//! Reproduce T11 with synthetic data, no daemon or provider credentials.
use branchraft_domain::accounting::*;
use branchraft_policy::{routing, usage};
use serde_json::json;

fn main() {
    let rank = |policy, pin: Option<&str>| {
        let d = routing::preview(
            "cart".to_owned().try_into().unwrap(),
            "logic",
            Preference {
                policy,
                pin: pin.map(|name| name.to_owned().try_into().unwrap()),
                cap_usd_micros: pin.and_then(|_| usage::units(10000)),
                ..Default::default()
            },
            routing::fixtures(),
            &routing::Context {
                fixture_workspace: true,
                ..Default::default()
            },
        )
        .unwrap();
        json!({"selected":d.selected,"selection":d.selection,"excluded":d.excluded,
            "scoresPpm":d.ranked.iter().map(|r|json!([r.profile.id,r.scores.total])).collect::<Vec<_>>()})
    };
    let attempts: Vec<Attempt> =
        serde_json::from_str(include_str!("../../../fixtures/cost/attempts.json")).unwrap();
    let mut charges: Vec<Charge> =
        serde_json::from_str(include_str!("../../../fixtures/cost/charges.json")).unwrap();
    let late = charges.remove(1);
    charges.push(charges[0].clone());
    let before = usage::report(Interval::default(), attempts.clone(), charges.clone()).unwrap();
    charges.push(late);
    let after = usage::report(Interval::default(), attempts, charges).unwrap();
    let result = json!({
        "synthetic":true,"balanced":rank(Policy::Balanced,None),"quality":rank(Policy::Quality,None),
        "cappedPin":rank(Policy::Balanced,Some("U")),
        "attempts":after.attempts.iter().map(|r|json!([r.run,r.provider,r.outcome])).collect::<Vec<_>>(),
        "beforeLateReceipt":{"spend":before.totals.spend,"costPerAccepted":before.totals.cost_per_accepted},
        "afterLateReceipt":{"spend":after.totals.spend,"costPerAccepted":after.totals.cost_per_accepted,
            "abandoned":after.totals.abandoned_spend.actual,"accepted":after.totals.accepted,
            "distinctReceipts":after.charges.len()}
    });
    println!("{}", serde_json::to_string_pretty(&result).unwrap());
}
