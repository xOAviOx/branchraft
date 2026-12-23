use branchraft_domain::accounting::*;
use branchraft_policy::usage::{history, report, units};
fn attempts() -> Vec<Attempt> {
    serde_json::from_str(include_str!("../../fixtures/cost/attempts.json")).unwrap()
}
fn charges() -> Vec<Charge> {
    serde_json::from_str(include_str!("../../fixtures/cost/charges.json")).unwrap()
}
#[test]
fn delayed_receipts_and_a_repair_by_another_provider() {
    let mut rows = charges();
    let late = rows.remove(1);
    rows.push(rows[0].clone());
    let incomplete = report(Interval::default(), attempts(), rows.clone()).unwrap();
    assert!(incomplete.totals.cost_per_accepted.is_none());
    assert_eq!(incomplete.totals.spend.missing, 1);
    assert_eq!(incomplete.totals.spend.partial, 2);
    assert_eq!(incomplete.totals.spend.known[0].micros.get(), 580);
    assert_eq!(incomplete.charges.len(), 2);
    rows.push(late);
    let full = report(Interval::default(), attempts(), rows.clone()).unwrap();
    assert_eq!(full.totals.spend.actual.unwrap().micros.get(), 680);
    assert_eq!(full.totals.abandoned_spend.actual.unwrap().micros.get(), 80);
    assert_eq!(full.totals.cost_per_accepted.unwrap().micros.get(), 600);
    assert_eq!(full.totals.accepted, 1);
    assert_eq!(full.totals.first_pass, 0);
    assert_eq!(full.totals.repairs, 1);
    let owner = full
        .by_agent
        .iter()
        .find(|b| b.agent.as_str() == "repair")
        .unwrap();
    assert_eq!(owner.metrics.accepted, 1);
    assert_eq!(
        owner.metrics.spend.actual.as_ref().unwrap().micros.get(),
        100
    );
    assert_eq!(
        owner
            .metrics
            .accepted_spend
            .actual
            .as_ref()
            .unwrap()
            .micros
            .get(),
        600
    );
    assert_eq!(
        full.by_agent
            .iter()
            .map(|b| b.metrics.accepted)
            .sum::<u32>(),
        1
    );
    let h = history(&attempts(), &rows).unwrap();
    let sample = h.iter().find(|s| s.profile.as_str() == "B").unwrap();
    assert_eq!(
        (sample.seconds, sample.cost, sample.first_pass),
        (Some(50), Some(600), false)
    );
}
#[test]
fn currency_corrections_and_account_only_records_do_not_inflate_actuals() {
    let mut c = charges();
    let mut adjusted = c[0].clone();
    adjusted.corrects = Some(c[0].reference.clone());
    adjusted.reference = "refund".to_owned().try_into().unwrap();
    adjusted.amount_micros = units(200).unwrap();
    c.push(adjusted.clone());
    let mut account = c[0].clone();
    account.reference = "subscription".to_owned().try_into().unwrap();
    account.run = None;
    c.push(account);
    let r = report(Interval::default(), attempts(), c.clone()).unwrap();
    assert_eq!(r.totals.spend.actual.unwrap().micros.get(), 380);
    assert_eq!(r.unallocated[0].micros.get(), 500);
    c[1].currency = "EUR".to_owned().try_into().unwrap();
    let mixed = report(Interval::default(), attempts(), c.clone()).unwrap();
    assert_eq!(mixed.totals.spend.known.len(), 2);
    assert!(mixed.totals.spend.actual.is_none());
    assert!(mixed.totals.cost_per_accepted.is_none());
    adjusted.reference = "other".to_owned().try_into().unwrap();
    c.push(adjusted);
    assert!(report(Interval::default(), attempts(), c).is_none());
}
#[test]
fn task_cohorts_keep_all_repairs_and_ignore_unverified_outcomes() {
    let r = report(
        Interval {
            from: 100,
            until: 130,
        },
        attempts(),
        charges(),
    )
    .unwrap();
    assert_eq!(r.attempts.len(), 2);
    assert_eq!(r.totals.accepted, 1);
    assert!(report(Interval::default(), attempts()[1..].to_vec(), charges()).is_none());
    let mut rows = attempts();
    rows[1].outcome = Outcome::Frozen;
    rows[2].outcome = Outcome::Cancelled;
    assert!(history(&rows, &charges()).unwrap().is_empty());
    let r = report(Interval::default(), rows, charges()).unwrap();
    assert_eq!(r.totals.accepted, 0);
    assert!(r.totals.cost_per_accepted.is_none());
    let mut c = charges();
    c[2].reference = c[1].reference.clone();
    assert!(report(Interval::default(), attempts(), c).is_none());
}

#[test]
fn a_reviewer_contributes_spend_once_and_the_latest_finish_is_first() {
    let mut rows = attempts();
    // The repair starts before the abandoned task but completes after it.
    rows[1].elapsed_seconds = Some(70);
    let mut review = rows[1].clone();
    review.review = true;
    review.agent = "reader".to_owned().try_into().unwrap();
    review.run = "review".to_owned().try_into().unwrap();
    review.profile = "reviewer".to_owned().try_into().unwrap();
    review.attempt = 1;
    review.elapsed_seconds = Some(20);
    let mut bills = charges();
    let mut receipt = bills[1].clone();
    receipt.reference = "line4".to_owned().try_into().unwrap();
    receipt.run = Some(review.run.clone());
    rows.push(review);
    bills.push(receipt);
    let samples = history(&rows, &bills).unwrap();
    assert_eq!(samples.len(), 2);
    assert_eq!(samples[0].profile.as_str(), "B");
    assert_eq!(samples[0].seconds, Some(90));
    assert_eq!(samples[0].cost, Some(700));
    let result = report(Interval::default(), rows, bills).unwrap();
    assert_eq!(result.totals.reviews, 1);
    assert_eq!(result.totals.accepted, 1);
    assert_eq!(result.totals.cost_per_accepted.unwrap().micros.get(), 700);
    let reader = result
        .by_agent
        .iter()
        .find(|r| r.agent.as_str() == "reader")
        .unwrap();
    assert_eq!(reader.metrics.accepted, 0);
    assert_eq!(
        reader.metrics.spend.actual.as_ref().unwrap().micros.get(),
        100
    );
}
