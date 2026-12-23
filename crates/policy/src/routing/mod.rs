//! The caller supplies one project's profiles, occupancy and outcome history.
//! This router never launches a process or authorizes a live account.
use crate::usage::{median, price, units};
use branchraft_domain::{TaskId, UsageId, accounting::*, meter::Tokens};

const SCALE: u64 = 1_000_000;
const TARGET: u32 = 300;
pub const VERSION: &str = "fixture-routing-v1";

pub fn fixtures() -> Vec<Profile> {
    serde_json::from_str(include_str!("../../../../fixtures/cost/profiles.json"))
        .expect("checked synthetic profiles")
}

#[derive(Default)]
pub struct Context {
    pub fixture_workspace: bool,
    pub busy: Vec<UsageId>,
    pub limited: Vec<UsageId>,
    /// Newest completed tasks first. Each task contributes at most once.
    pub history: Vec<Sample>,
}
pub struct Sample {
    pub profile: UsageId,
    pub provider: String,
    pub model: String,
    pub mode: String,
    pub class: String,
    pub first_pass: bool,
    pub seconds: Option<u32>,
    pub cost: Option<u64>,
}

fn weights(policy: Policy) -> Weights {
    let (quality, cost, speed) = match policy {
        Policy::Economy => (35, 55, 10),
        Policy::Balanced => (60, 25, 15),
        Policy::Quality => (85, 5, 10),
    };
    Weights {
        quality,
        cost,
        speed,
    }
}
fn exclude(p: &Profile, w: &Preference, c: &Context) -> Option<Reason> {
    use Reason::*;
    if !p.enabled {
        return Some(Disabled);
    }
    if !p.available || p.mode != "managed" {
        return Some(Incompatible);
    }
    if !p.trusted || !c.fixture_workspace {
        return Some(Untrusted);
    }
    if !p.authorized {
        return Some(Unauthorized);
    }
    if !p.account_confirmed || p.metered_fallback {
        return Some(AccountUnconfirmed);
    }
    if p.account != Account::Fixture {
        return Some(ExternalInference);
    }
    if c.limited.contains(&p.id) {
        return Some(Quota);
    }
    if c.busy.iter().filter(|id| **id == p.id).count() >= p.capacity as usize {
        return Some(Capacity);
    }
    if !w.requires.iter().all(|cap| p.capabilities.contains(cap))
        || !p.capabilities.contains(&Capability::Structured)
    {
        return Some(MissingCapability);
    }
    match p.context {
        None => Some(ContextUnknown),
        Some(limit) if limit < w.context => Some(ContextTooSmall),
        _ => None,
    }
}
fn ratio(target: u64, value: u64) -> u32 {
    let n = target as u128;
    let d = n + value as u128;
    ((n * SCALE as u128 + d / 2) / d) as u32
}
fn score(w: &Weights, q: u32, c: u32, s: u32) -> Scores {
    let total = (q * w.quality as u32 + c * w.cost as u32 + s * w.speed as u32 + 50) / 100;
    Scores {
        quality: q,
        cost: c,
        speed: s,
        total,
    }
}
fn forecast(p: &Profile, t: Tokens) -> Option<u64> {
    let rates = p.rates.as_ref()?;
    if rates.currency.as_str() != "USD" {
        return None;
    }
    price(t, rates).map(|n| n.get())
}

/// All normalized scores use integer millionths, rounded to nearest.
pub fn preview(
    task: TaskId,
    class: &str,
    w: Preference,
    profiles: Vec<Profile>,
    ctx: &Context,
) -> Option<Decision> {
    let v = &w.predicted;
    let tokens = Tokens {
        input: v.input.into(),
        cached: v.cached.into(),
        cache_write: v.cache_write.into(),
        output: v.output.into(),
        reasoning: None,
    };
    if !tokens.valid()
        || w.context == 0
        || v.input.checked_add(v.output)? > w.context
        || w.requires.len() > 3
        || profiles.len() > 32
    {
        return None;
    }
    let weights = weights(w.policy);
    let mut seen = std::collections::HashSet::new();
    let mut excluded = vec![];
    let mut ranked = vec![];
    for p in profiles {
        let prior = p.prior_ppm.unwrap_or(500000);
        if !seen.insert(p.id.clone()) || prior > 1_000_000 {
            return None;
        }
        if let Some(reason) = exclude(&p, &w, ctx) {
            excluded.push(Excluded {
                profile: p.id,
                reason,
            });
            continue;
        }
        let samples: Vec<_> = ctx
            .history
            .iter()
            .filter(|s| {
                s.profile == p.id
                    && s.class == class
                    && s.provider == p.provider
                    && s.model == p.model
                    && s.mode == p.mode
            })
            .take(30)
            .collect();
        let hits = samples.iter().filter(|s| s.first_pass).count() as u64;
        let count = samples.len() as u64;
        let q = ((hits * SCALE + 5 * prior as u64 + (count + 5) / 2) / (count + 5)) as u32;
        let seconds = median(samples.iter().filter_map(|s| s.seconds.map(u64::from)))
            .map(|v| v as u32)
            .or(p.median_seconds);
        let speed = seconds.map_or(500000, |v| ratio(TARGET.into(), v.into()));
        let historical = median(samples.iter().filter_map(|s| s.cost));
        let predicted = historical.or_else(|| forecast(&p, tokens));
        if let Some(cap) = w.cap_usd_micros {
            let blocked = match (predicted, p.bound_usd_micros) {
                (None, _) => Some(Reason::UnknownPrice),
                (_, None) => Some(Reason::UnknownBound),
                (Some(n), Some(bound)) if bound > cap || n > cap.get() => Some(Reason::OverBudget),
                _ => None,
            };
            if let Some(reason) = blocked {
                excluded.push(Excluded {
                    profile: p.id,
                    reason,
                });
                continue;
            }
        }
        let prediction = if historical.is_some() {
            Basis::History
        } else if predicted.is_some() {
            Basis::RateCard
        } else {
            Basis::Unknown
        };
        ranked.push(Ranked {
            profile: p,
            samples: count as u16,
            provisional: count < 5,
            predicted_usd_micros: match predicted {
                Some(n) => Some(units(n)?),
                None => None,
            },
            prediction,
            median_seconds: seconds,
            scores: score(&weights, q, 0, speed),
        });
    }
    let reference = median(
        ranked
            .iter()
            .filter_map(|r| r.predicted_usd_micros.map(|v| v.get()))
            .filter(|v| *v > 0),
    )
    .unwrap_or(1);
    for row in &mut ranked {
        let cost = row
            .predicted_usd_micros
            .map_or(0, |v| ratio(reference, v.get()));
        row.scores = score(&weights, row.scores.quality, cost, row.scores.speed);
    }
    ranked.sort_by(|a, b| {
        b.scores
            .total
            .cmp(&a.scores.total)
            .then_with(|| b.scores.quality.cmp(&a.scores.quality))
            .then_with(|| a.profile.id.as_str().cmp(b.profile.id.as_str()))
    });
    let (selected, selection) = match &w.pin {
        Some(id) if ranked.iter().any(|r| &r.profile.id == id) => {
            (Some(id.clone()), Selection::Pinned)
        }
        Some(_) => (None, Selection::OverrideIneligible),
        None => match ranked.first() {
            Some(row) => (Some(row.profile.id.clone()), Selection::Ranked),
            None => (None, Selection::NoEligibleProfile),
        },
    };
    Some(Decision {
        task,
        class: class.into(),
        version: VERSION.into(),
        preference: w,
        weights,
        reference_usd_micros: units(reference)?,
        target_seconds: TARGET,
        ranked,
        excluded,
        selected,
        selection,
    })
}
