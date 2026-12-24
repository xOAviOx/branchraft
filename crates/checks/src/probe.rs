//! Observer outputs and the approved product rule are independent gates.
use crate::{
    Probe, Witness,
    runner::{Modules, Observation, Result, Sample},
    sha,
};
use std::path::Path;

const GRID: usize = 42;
const SEED: u32 = 20261223;
const GENERATED: usize = 32;
const ANCHORS: [Sample; 6] = [
    (9999, 0),
    (10000, 0),
    (10000, 1),
    (10000, 2),
    (10001, 1),
    (11000, 1500),
];

fn points() -> Vec<Sample> {
    let mut all = vec![];
    for subtotal in [9500, 9999, 10000, 10500, 11000, 11500, 12000] {
        for coupon in [0, 1, 500, 1000, 1500, 2000] {
            all.push((subtotal, coupon));
        }
    }
    // A bounded deterministic generator biased towards both shipping cliffs.
    // Force the readable $110 example, a tie, an empty cart and a full coupon.
    all.extend([(11000, 1500), (11000, 1000), (0, 0), (10000, 10000)]);
    let mut seed = SEED;
    for i in 4..GENERATED {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let coupon = seed % 2501;
        let subtotal = 9999 + (seed >> 24) % 3 + if i % 2 == 0 { coupon } else { 0 };
        all.push((subtotal, coupon));
    }
    all.extend(ANCHORS);
    // The finite shrink set starts at the trigger boundary and walks down to
    // one cent. Only observed, reproduced failures can be selected.
    for coupon in [1500, 750, 375, 187, 93, 46, 23, 11, 5, 2, 1, 0] {
        all.push((10000, coupon));
    }
    all
}

fn witness((subtotal, coupon): Sample, row: Observation, policy: Option<&str>) -> Result<Witness> {
    let (Some(unlocked), Some(shipping_cents)) = row else {
        return Err("Missing surface");
    };
    if coupon > subtotal || !matches!(shipping_cents, 0 | 800) {
        return Err("Outside approved shipping scope");
    }
    let expected = match policy {
        None => None,
        Some("before") => Some(subtotal >= 10000),
        Some("after") => Some(subtotal >= 10000 + coupon),
        _ => return Err("Unrecognized shipping policy"),
    };
    Ok(Witness {
        subtotal,
        coupon,
        unlocked,
        shipping_cents,
        expected,
    })
}
fn disagrees(w: &Witness) -> bool {
    w.unlocked != (w.shipping_cents == 0)
}
fn cart_failure(w: &Witness) -> bool {
    w.expected.is_some_and(|expected| w.unlocked != expected)
}
fn quote_failure(w: &Witness) -> bool {
    w.expected
        .is_some_and(|expected| (w.shipping_cents == 0) != expected)
}
fn violates(w: &Witness) -> bool {
    cart_failure(w) || quote_failure(w)
}

fn replay(initial: &[Observation], repeated: &[Observation]) -> Result<()> {
    if initial != repeated {
        Err("Non-reproducible observation")
    } else {
        Ok(())
    }
}

pub(crate) fn collect(
    root: &Path,
    id: &str,
    policy: Option<&str>,
    modules: &Modules,
) -> Result<(Probe, String)> {
    let inputs = points();
    let (records, digest) = modules.run(root, id, &inputs)?;
    // Re-run every case twice, each time in a fresh process and empty directory.
    for _ in 0..2 {
        replay(&records, &modules.run(root, id, &inputs)?.0)?;
    }
    let rows: Vec<_> = inputs
        .into_iter()
        .zip(records)
        .map(|(input, obs)| witness(input, obs, policy))
        .collect::<Result<_>>()?;
    let grid = &rows[..GRID];
    let count = |pred: fn(&Witness) -> bool| grid.iter().filter(|w| pred(w)).count() as u32;
    let first = rows.iter().find(|w| disagrees(w)).cloned();
    let first_policy = rows.iter().find(|w| violates(w)).cloned();
    let mut shrink_path = vec![];
    let issue: fn(&Witness) -> bool = if first.is_some() { disagrees } else { violates };
    let generated = &rows[GRID..GRID + GENERATED];
    if let Some(bad) = generated.iter().find(|w| issue(w)) {
        shrink_path.push(bad.clone());
        for candidate in &rows[GRID + GENERATED + ANCHORS.len()..] {
            let last = shrink_path.last().expect("initial failing case");
            if issue(candidate)
                && candidate.subtotal <= last.subtotal
                && candidate.coupon <= last.coupon
                && candidate != last
            {
                shrink_path.push(candidate.clone());
            }
        }
    }
    let probe = Probe {
        cases: GRID as u32,
        disagreements: count(disagrees),
        cart_failures: policy.map(|_| count(cart_failure)),
        quote_failures: policy.map(|_| count(quote_failure)),
        first,
        first_policy,
        seed: SEED,
        replay: "shipping-grid-v1".into(),
        observer: "cart-bool-quote-cents-v1".into(),
        scope: "US domestic standard, USD cents, no tax or membership".into(),
        generated: GENERATED as u32,
        shrunk: shrink_path.last().cloned(),
        shrink_path,
        reproductions: 2,
        boundary: rows[GRID + GENERATED..GRID + GENERATED + ANCHORS.len()].to_vec(),
        coverage_digest: sha(serde_json::to_vec(&rows).expect("typed observations")),
    };
    Ok((probe, digest))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_or_unstable_observations_never_pass() {
        assert!(witness((0, 1), (Some(false), Some(800)), None).is_err());
        assert!(witness((0, 0), (None, Some(800)), None).is_err());
        assert!(witness((0, 0), (Some(false), Some(8)), None).is_err());
        let mut pair = [(Some(true), Some(0))];
        let a = pair;
        pair[0].1 = Some(800);
        assert_eq!(replay(&a, &pair), Err("Non-reproducible observation"));
    }
    #[test]
    fn deterministic_valid_sample_budget() {
        let all = points();
        assert_eq!(all, points());
        assert_eq!(all.len(), GRID + GENERATED + ANCHORS.len() + 12);
        assert!(all.iter().all(|(s, c)| c <= s));
    }
}
