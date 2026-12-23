//! Integer micro-units. Only externally sourced records contribute to actuals.
mod report;
use branchraft_domain::{MicroUnits, accounting::Rates, meter::Tokens};
pub use report::{history, report};

pub fn units(n: u64) -> Option<MicroUnits> {
    if n > i64::MAX as u64 {
        return None;
    }
    n.to_string().try_into().ok()
}

pub(crate) fn median(data: impl Iterator<Item = u64>) -> Option<u64> {
    let mut v: Vec<_> = data.collect();
    v.sort_unstable();
    let hi = *v.get(v.len() / 2)?;
    let lo = v[(v.len() - 1) / 2];
    Some(lo + (hi - lo).div_ceil(2))
}

/// Rates are micro-units per million tokens. Cache and reasoning are subsets.
pub fn price(t: Tokens, card: &Rates) -> Option<MicroUnits> {
    if !t.valid() {
        return None;
    }
    let mut numerator = 0u128;
    for (count, rate) in [
        (t.uncached()?, Some(card.input)),
        (t.cached, card.cached),
        (t.cache_write, card.cache_write),
        (t.output, Some(card.output)),
    ] {
        if count > 0 {
            numerator += u128::from(count) * u128::from(rate?);
        }
    }
    units(((numerator + 500000) / 1000000).try_into().ok()?)
}
