//! A report selects whole tasks by first assignment. Every linked attempt travels
//! with its task, even when a repair or billing record arrives after the interval.
use super::{median, units};
use crate::routing::Sample;
use branchraft_domain::{RunId, TaskId, accounting::*};
use std::collections::{BTreeMap, HashMap, HashSet};

type Ledger<'a> = HashMap<Option<&'a RunId>, Vec<&'a Charge>>;

/// Source references are unique within one project. A correction must point
/// to a current entry for the same run, source and currency. Keep the audit trail.
fn reconcile(rows: &[Charge]) -> Option<Ledger<'_>> {
    let mut seen = HashMap::new();
    let mut current = HashMap::new();
    for row in rows {
        let id = (&row.source, &row.reference);
        if let Some(old) = seen.insert(id, row) {
            if old != row {
                return None;
            }
            continue;
        }
        if let Some(prior) = &row.corrects {
            let old: &Charge = current.remove(&(&row.source, prior))?;
            if old.run != row.run || old.currency != row.currency {
                return None;
            }
        }
        current.insert(id, row);
    }
    let mut ledger = Ledger::new();
    for row in current.into_values() {
        ledger.entry(row.run.as_ref()).or_default().push(row);
    }
    Some(ledger)
}
fn money<'a>(charges: impl Iterator<Item = &'a Charge>) -> Option<Vec<Money>> {
    let mut sums = BTreeMap::new();
    for c in charges {
        let total = sums.entry(c.currency.as_str()).or_insert(0u64);
        *total = total.checked_add(c.amount_micros.get())?;
    }
    sums.into_iter()
        .map(|(currency, v)| {
            Some(Money {
                currency: currency.to_owned().try_into().ok()?,
                micros: units(v)?,
            })
        })
        .collect()
}
fn spend(rows: &[&Attempt], ledger: &Ledger<'_>) -> Option<Spend> {
    let mut missing = 0;
    let mut partial = 0;
    let mut missing_estimates = 0;
    let mut estimate = 0u64;
    let mut items = vec![];
    for r in rows {
        if r.usage.incomplete {
            partial += 1;
        }
        match ledger.get(&Some(&r.run)) {
            Some(charges) => items.extend(charges.iter().copied()),
            None => missing += 1,
        }
        match r.usage.estimate_usd_micros {
            Some(v) => estimate = estimate.checked_add(v.get())?,
            None => missing_estimates += 1,
        }
    }
    let known = money(items.into_iter())?;
    let actual = if missing == 0 && known.len() == 1 {
        Some(known[0].clone())
    } else {
        None
    };
    let estimated_usd_micros = if rows.len() > missing_estimates as usize {
        Some(units(estimate)?)
    } else {
        None
    };
    Some(Spend {
        missing,
        partial,
        known,
        actual,
        estimated_usd_micros,
        missing_estimates,
    })
}

fn final_runs<'a>(rows: &[&'a Attempt]) -> HashMap<&'a TaskId, &'a Attempt> {
    let mut last = HashMap::new();
    for &r in rows.iter().filter(|r| !r.review) {
        let prior = last.entry(&r.task).or_insert(r);
        if r.attempt > prior.attempt {
            *prior = r;
        }
    }
    last
}

fn metrics(rows: &[&Attempt], all: &[&Attempt], ledger: &Ledger<'_>) -> Option<Productivity> {
    let last = final_runs(all);
    let owns = |r: &Attempt| rows.iter().any(|a| a.run == r.run);
    let selected = |state| {
        last.values()
            .filter(|r| r.outcome == state && owns(r))
            .map(|r| &r.task)
            .collect::<HashSet<_>>()
    };
    let accepted = selected(Outcome::Accepted);
    let abandoned = selected(Outcome::Abandoned);
    let related = |tasks: &HashSet<&TaskId>| {
        all.iter()
            .copied()
            .filter(|a| tasks.contains(&a.task))
            .collect::<Vec<_>>()
    };
    let accepted_spend = spend(&related(&accepted), ledger)?;
    let abandoned_spend = spend(&related(&abandoned), ledger)?;
    let count = accepted.len() as u64;
    let cost_per_accepted = match &accepted_spend.actual {
        Some(m) if count > 0 => Some(Money {
            currency: m.currency.clone(),
            micros: units((m.micros.get() + count / 2) / count)?,
        }),
        _ => None,
    };
    let time = |f: fn(&Attempt) -> Option<u32>| {
        median(rows.iter().filter_map(|a| f(a).map(u64::from))).map(|n| n as u32)
    };
    Some(Productivity {
        assigned: rows.iter().map(|r| &r.task).collect::<HashSet<_>>().len() as u32,
        accepted: count as u32,
        attempts: rows.len() as u32,
        first_pass: accepted.iter().filter(|id| last[*id].attempt == 1).count() as u32,
        failed: selected(Outcome::Failed).len() as u32,
        abandoned: abandoned.len() as u32,
        reviews: rows.iter().filter(|r| r.review).count() as u32,
        repairs: rows.iter().filter(|r| !r.review && r.attempt > 1).count() as u32,
        human_decisions: rows
            .iter()
            .try_fold(0u32, |sum, r| sum.checked_add(r.human_decisions))?,
        median_elapsed_seconds: time(|a| a.elapsed_seconds),
        median_queue_seconds: time(|a| a.queue_seconds),
        spend: spend(rows, ledger)?,
        accepted_spend,
        abandoned_spend,
        cost_per_accepted,
    })
}

pub fn report(period: Interval, attempts: Vec<Attempt>, charges: Vec<Charge>) -> Option<Report> {
    if period.from >= period.until {
        return None;
    }
    let mut first = HashMap::new();
    let mut ids = HashSet::new();
    let mut keys = HashSet::new();
    for a in &attempts {
        if !ids.insert(&a.run)
            || a.attempt == 0
            || (!a.review && !keys.insert((&a.task, a.attempt)))
        {
            return None;
        }
        let t = first.entry(a.task.clone()).or_insert(a.started);
        *t = (*t).min(a.started);
    }
    // Missing generations would make an accepted task look cheaper.
    if keys
        .iter()
        .any(|(task, n)| *n > 1 && !keys.contains(&(*task, n - 1)))
    {
        return None;
    }
    // The store supplies unallocated records from this interval, and all
    // linked invoices for selected attempts, including late corrections.
    let attempts = attempts
        .into_iter()
        .filter(|a| (period.from..period.until).contains(&first[&a.task]))
        .collect::<Vec<_>>();
    let mut charges = charges
        .into_iter()
        .filter(|c| {
            c.run
                .as_ref()
                .is_none_or(|id| attempts.iter().any(|r| r.run == *id))
        })
        .collect::<Vec<_>>();
    let ledger = reconcile(&charges)?;
    let unallocated = money(ledger.get(&None).into_iter().flatten().copied())?;
    let all: Vec<_> = attempts.iter().collect();
    let mut groups = BTreeMap::new();
    for &a in &all {
        let key = (
            a.agent.as_str(),
            a.profile.as_str(),
            &a.provider,
            &a.model,
            &a.class,
            &a.mode,
        );
        groups.entry(key).or_insert_with(Vec::new).push(a);
    }
    let mut by_agent = vec![];
    for group in groups.values() {
        let a = group[0];
        by_agent.push(Breakdown {
            agent: a.agent.clone(),
            profile: a.profile.clone(),
            provider: a.provider.clone(),
            model: a.model.clone(),
            class: a.class.clone(),
            mode: a.mode.clone(),
            metrics: metrics(group, &all, &ledger)?,
        });
    }
    let totals = metrics(&all, &all, &ledger)?;
    let mut references = HashSet::new();
    charges.retain(|c| references.insert((c.source.clone(), c.reference.clone())));
    Some(Report {
        period,
        totals,
        by_agent,
        attempts,
        charges,
        unallocated,
    })
}

/// Only terminal, comparable outcomes are learning signals. A frozen tree or
/// agent report cannot imply acceptance. Include retry spend from other profiles.
pub fn history(attempts: &[Attempt], charges: &[Charge]) -> Option<Vec<Sample>> {
    let ledger = reconcile(charges)?;
    let all: Vec<_> = attempts.iter().collect();
    let mut terminal: Vec<_> = final_runs(&all)
        .into_values()
        .filter(|r| {
            matches!(
                r.outcome,
                Outcome::Accepted | Outcome::Failed | Outcome::Abandoned
            )
        })
        .collect();
    // Concurrent work can finish in a different order from assignment.
    // The start is the only known lower bound for older untimed outcomes.
    let finish =
        |a: &Attempt| u64::from(a.started) + u64::from(a.elapsed_seconds.unwrap_or_default());
    terminal.sort_by(|a, b| {
        finish(b)
            .cmp(&finish(a))
            .then_with(|| a.run.as_str().cmp(b.run.as_str()))
    });
    let mut out = vec![];
    for r in terminal {
        let linked: Vec<_> = all.iter().copied().filter(|a| a.task == r.task).collect();
        let paid = spend(&linked, &ledger)?.actual;
        let cost = paid
            .filter(|m| m.currency.as_str() == "USD")
            .map(|m| m.micros.get());
        let seconds = linked
            .iter()
            .filter(|a| !a.review)
            .try_fold(0u32, |t, a| t.checked_add(a.elapsed_seconds?));
        out.push(Sample {
            profile: r.profile.clone(),
            provider: r.provider.clone(),
            model: r.model.clone(),
            mode: r.mode.clone(),
            class: r.class.clone(),
            first_pass: r.outcome == Outcome::Accepted && r.attempt == 1,
            seconds,
            cost,
        });
    }
    Some(out)
}
