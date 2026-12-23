use branchraft_domain::{accounting::*, meter::Tokens};
use branchraft_policy::{
    routing::*,
    usage::{price, units},
};

fn context() -> Context {
    Context {
        fixture_workspace: true,
        ..Default::default()
    }
}
fn choose(w: Preference, profiles: Vec<Profile>, ctx: &Context) -> Decision {
    preview(
        "cart".to_owned().try_into().unwrap(),
        "ui",
        w,
        profiles,
        ctx,
    )
    .unwrap()
}
#[test]
fn published_example_changes_winner_and_reports_provisional_unknowns() {
    for (policy, winner, a, b) in [
        (Policy::Balanced, "B", 665000, 765000),
        (Policy::Quality, "A", 825000, 742500),
        (Policy::Economy, "B", 475000, 817500),
    ] {
        let d = choose(
            Preference {
                policy,
                ..Default::default()
            },
            fixtures(),
            &context(),
        );
        assert_eq!(d.selected.unwrap().as_str(), winner);
        let score = |id| {
            d.ranked
                .iter()
                .find(|r| r.profile.id.as_str() == id)
                .unwrap()
        };
        assert_eq!(score("A").scores.total, a);
        assert_eq!(score("B").scores.total, b);
        assert!(score("U").provisional);
        assert_eq!(score("U").predicted_usd_micros, None);
        assert_eq!(score("U").scores.cost, 0);
        assert_eq!(d.reference_usd_micros.get(), 900);
    }
}
#[test]
fn a_pin_cannot_bypass_safety_or_missing_bounds() {
    let pin = |name: &str| Preference {
        pin: Some(name.to_owned().try_into().unwrap()),
        cap_usd_micros: units(1000),
        ..Default::default()
    };
    let mut profiles = fixtures();
    profiles[1].bound_usd_micros = None;
    let d = choose(pin("U"), profiles, &context());
    assert!(d.selected.is_none());
    assert_eq!(d.selection, Selection::OverrideIneligible);
    for reason in [
        Reason::UnknownBound,
        Reason::UnknownPrice,
        Reason::OverBudget,
    ] {
        assert!(d.excluded.iter().any(|e| e.reason == reason));
    }
    let mut profiles = fixtures();
    profiles[0].account = Account::Metered;
    profiles[1].metered_fallback = true;
    profiles[2].trusted = false;
    profiles[3].authorized = false;
    let d = choose(pin("B"), profiles, &context());
    assert!(d.ranked.is_empty());
    assert_eq!(d.excluded[0].reason, Reason::ExternalInference);
    assert_eq!(d.excluded[1].reason, Reason::AccountUnconfirmed);
    let mut ctx = context();
    ctx.limited.push("B".to_owned().try_into().unwrap());
    assert_eq!(
        choose(pin("B"), fixtures(), &ctx).selection,
        Selection::OverrideIneligible
    );
    assert!(
        choose(Preference::default(), fixtures(), &Context::default())
            .selected
            .is_none()
    );
}
#[test]
fn limit_to_thirty_comparable_completed_tasks_before_scoring() {
    let mut c = context();
    let p = fixtures().remove(0);
    for i in 0..34 {
        c.history.push(Sample {
            profile: p.id.clone(),
            provider: p.provider.clone(),
            model: p.model.clone(),
            mode: p.mode.clone(),
            class: if i == 0 { "test" } else { "ui" }.into(),
            first_pass: i == 0 || i > 30,
            seconds: Some(60),
            cost: Some(200),
        });
    }
    let d = choose(
        Preference {
            pin: Some(p.id.clone()),
            ..Default::default()
        },
        fixtures(),
        &c,
    );
    let row = d.ranked.iter().find(|r| r.profile.id == p.id).unwrap();
    assert_eq!(row.samples, 30);
    assert_eq!(row.scores.quality, 128571);
    assert_eq!(row.prediction, Basis::History);
    assert_eq!(d.selected, Some(p.id));
    assert_eq!(d.selection, Selection::Pinned);
}
#[test]
fn disjoint_buckets_round_once_and_missing_rates_stay_unknown() {
    let mut card = fixtures().remove(1).rates.unwrap();
    card.input = 250000;
    card.cached = Some(250000);
    card.cache_write = Some(250000);
    card.output = 250000;
    let t = Tokens {
        input: 3,
        cached: 1,
        cache_write: 1,
        output: 1,
        reasoning: Some(1),
    };
    assert_eq!(price(t, &card), units(1));
    card.cache_write = None;
    assert_eq!(price(t, &card), None);
    assert_eq!(
        price(
            Tokens {
                cache_write: 0,
                ..t
            },
            &card
        ),
        units(1)
    );
    assert_eq!(price(Tokens { cached: 4, ..t }, &card), None);
}

#[test]
fn capability_context_capacity_and_stable_ties_precede_manual_selection() {
    let mut ctx = context();
    let mut profiles = fixtures();
    profiles[0].context = None;
    profiles[1].context = Some(1024);
    profiles[2].capabilities.clear();
    ctx.busy = vec![profiles[3].id.clone(); 2];
    let d = choose(Preference::default(), profiles, &ctx);
    assert_eq!(d.selection, Selection::NoEligibleProfile);
    assert_eq!(
        d.excluded.iter().map(|x| x.reason).collect::<Vec<_>>(),
        [
            Reason::ContextUnknown,
            Reason::ContextTooSmall,
            Reason::MissingCapability,
            Reason::Capacity
        ]
    );
    let a = fixtures().remove(0);
    let mut b = a.clone();
    b.id = "B".to_owned().try_into().unwrap();
    let pair = vec![b, a];
    let decision = choose(Preference::default(), pair, &context());
    assert_eq!(decision.selected.unwrap().as_str(), "A");
    let invalid = Preference {
        context: 1,
        ..Default::default()
    };
    assert!(
        preview(
            "bad".to_owned().try_into().unwrap(),
            "ui",
            invalid,
            fixtures(),
            &context()
        )
        .is_none()
    );
}
