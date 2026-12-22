use branchraft_domain::{PlanSpec, Scope, Work};
use branchraft_store::{Error, Result};
use std::collections::HashSet;

pub(crate) fn shipping() -> PlanSpec {
    serde_json::from_str(include_str!("../../../fixtures/plans/shipping.json"))
        .expect("checked fixture")
}

pub(crate) fn text(s: &str, limit: usize) -> Result<()> {
    if s.trim().is_empty()
        || s.len() > limit
        || s.chars().any(|c| c.is_control() && c != '\n' && c != '\t')
        || [
            "bearer ",
            "sk-",
            "ghp_",
            "github_pat_",
            "api_key",
            "password=",
            "-----begin ",
            "token=",
            "authorization:",
        ]
        .iter()
        .any(|marker| s.to_ascii_lowercase().contains(marker))
        || s.split(|c: char| !c.is_ascii_hexdigit())
            .any(|word| word.len() >= 64)
    {
        return Err(Error::Invalid);
    }
    Ok(())
}

fn work(task: &mut Work) -> Result<Vec<Scope>> {
    text(&task.goal, 512)?;
    if task.id.as_str().len() > 48
        || !matches!(task.kind.as_str(), "ui" | "logic" | "test")
        || task.writes.is_empty()
        || task.writes.len() > 16
        || task.checks.is_empty()
        || task.checks.len() > 8
        || !task
            .checks
            .iter()
            .all(|c| matches!(c.as_str(), "cart-unit" | "quote-unit" | "fixture-unit"))
        || task.needs.len() > 31
        || task.needs.iter().collect::<HashSet<_>>().len() != task.needs.len()
    {
        return Err(Error::Invalid);
    }
    if task.agent.as_str() == "auto" {
        task.agent = task
            .id
            .as_str()
            .to_owned()
            .try_into()
            .map_err(|_| Error::Invalid)?;
    }
    let mut scopes: Vec<Scope> = vec![];
    for raw in &task.writes {
        text(raw, 256)?;
        let s = Scope::parse(raw).ok_or(Error::Invalid)?;
        if scopes.iter().any(|old| old.conflicts(&s)) || branchraft_git::sensitive(s.path()) {
            return Err(Error::Invalid);
        }
        scopes.push(s);
    }
    Ok(scopes)
}

pub(crate) fn child(mut proposed: Work, parent: &Work) -> Result<Work> {
    let scopes = work(&mut proposed)?;
    if proposed.needs != [parent.id.clone()]
        || proposed.id == parent.id
        || proposed.agent == parent.agent
        || !proposed.checks.iter().all(|c| parent.checks.contains(c))
        || scopes.iter().any(|s| {
            !parent.writes.iter().any(|raw| {
                Scope::parse(raw).is_some_and(|p| {
                    if p.path() == s.path() {
                        p.subtree() == s.subtree()
                    } else {
                        p.subtree()
                            && s.path()
                                .strip_prefix(p.path())
                                .is_some_and(|tail| tail.starts_with('/'))
                    }
                })
            })
        })
    {
        return Err(Error::Denied);
    }
    Ok(proposed)
}

/// Normalize the approved graph before displaying it. Any inserted dependency
/// is visible in the draft. Stable ID order breaks ties in a topological layer.
pub fn validate(mut plan: PlanSpec) -> Result<PlanSpec> {
    if !(1..=32).contains(&plan.tasks.len())
        || !(1..=2).contains(&plan.max_parallel)
        || !(1..=3600).contains(&plan.limits.max_wall_seconds)
        || !(1..=64).contains(&plan.limits.max_attempts)
        || plan.limits.external_inference
        || plan.limits.max_repairs > 1
        || plan.combined_checks.is_empty()
        || plan.combined_checks.len() > 8
        || !plan.combined_checks.iter().all(|c| {
            matches!(
                c.as_str(),
                "shipping-policy" | "shipping-parity" | "fixture-combined"
            )
        })
    {
        return Err(Error::Invalid);
    }
    plan.tasks.sort_by(|a, b| a.id.as_str().cmp(b.id.as_str()));
    let mut pending = std::mem::take(&mut plan.tasks);
    let mut known = HashSet::new();
    let mut groups: Vec<(usize, Vec<Scope>)> = vec![];
    while !pending.is_empty() {
        let next = pending
            .iter()
            .position(|w| w.needs.iter().all(|n| known.contains(n)))
            .ok_or(Error::Invalid)?;
        let mut task = pending.remove(next);
        let paths = work(&mut task)?;
        if !known.insert(task.id.clone()) {
            return Err(Error::Invalid);
        }
        for (index, prior) in groups.iter().rev() {
            if prior.iter().any(|a| paths.iter().any(|b| a.conflicts(b))) {
                let before = &plan.tasks[*index].id;
                if !task.needs.contains(before) {
                    task.needs.push(before.clone());
                }
                break;
            }
        }
        groups.push((plan.tasks.len(), paths));
        plan.tasks.push(task);
    }
    Ok(plan)
}
