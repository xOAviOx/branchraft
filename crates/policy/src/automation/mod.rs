//! Deliberately narrow opt-in policy for the reviewed shipping fixture.
use branchraft_domain::Scope;

#[derive(Default)]
pub struct Inputs<'a> {
    pub enabled: bool,
    pub paused: bool,
    pub complete: bool,
    pub head_matches: bool,
    pub policy_matches: bool,
    pub budget_known: bool,
    pub contained: bool,
    pub paths: &'a [String],
}
pub fn decide(i: &Inputs<'_>) -> Result<(), &'static str> {
    if !i.enabled {
        return Err("automation_disabled");
    }
    if i.paused {
        return Err("dispatch_paused");
    }
    if !i.complete {
        return Err("proof_incomplete");
    }
    if !i.head_matches {
        return Err("head_changed");
    }
    if !i.policy_matches {
        return Err("policy_changed");
    }
    if !i.budget_known {
        return Err("budget_unknown");
    }
    if !i.contained {
        return Err("containment_unknown");
    }
    if i.paths.is_empty()
        || i.paths.iter().any(|p| {
            Scope::parse(p).is_none() || !matches!(p.as_str(), "src/cart.ts" | "src/quote.ts")
        })
    {
        return Err("path_not_allowed");
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_low_risk_policy_never_overrides_a_missing_gate() {
        let paths = vec!["src/cart.ts".into(), "src/quote.ts".into()];
        let valid = || Inputs {
            enabled: true,
            paused: false,
            complete: true,
            head_matches: true,
            policy_matches: true,
            budget_known: true,
            contained: true,
            paths: &paths,
        };
        assert!(decide(&valid()).is_ok());
        for n in 0..7 {
            let mut i = valid();
            match n {
                0 => i.enabled = false,
                1 => i.paused = true,
                2 => i.complete = false,
                3 => i.head_matches = false,
                4 => i.policy_matches = false,
                5 => i.budget_known = false,
                _ => i.contained = false,
            }
            assert!(decide(&i).is_err());
        }
        let forbidden = vec!["Cargo.lock".into()];
        assert!(
            decide(&Inputs {
                paths: &forbidden,
                ..valid()
            })
            .is_err()
        );
    }
}
