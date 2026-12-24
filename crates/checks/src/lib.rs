//! Trusted offline checks. Only four exact reviewed shipping modules are executable.
//! Candidate bytes can select one of those modules, never supply code or arguments.
mod probe;
mod runner;
use runner::{Modules, Result};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::time::Instant;

macro_rules! record {
    ($name:ident { $($field:ident:$ty:ty),* $(,)? }) => {
        #[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize,JsonSchema)]
        #[serde(deny_unknown_fields, rename_all="camelCase")]
        pub struct $name { $(pub $field:$ty,)* }
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "CheckStatus")]
pub enum Status {
    Passed,
    Failed,
    Inconclusive,
}
impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::Inconclusive => "inconclusive",
        }
    }
}

record!(Check {
    id: String,
    status: Status,
    detail: String,
    digest: String,
    duration_ms: u32
});
record!(Witness {
    subtotal:u32, coupon:u32, unlocked:bool, shipping_cents:u32, expected:Option<bool>
});
record!(Probe {
    cases:u32, disagreements:u32, cart_failures:Option<u32>, quote_failures:Option<u32>,
    first:Option<Witness>, first_policy:Option<Witness>, seed:u32, replay:String,
    observer:String, scope:String, generated:u32, shrunk:Option<Witness>, shrink_path:Vec<Witness>,
    reproductions:u32, boundary:Vec<Witness>, coverage_digest:String
});
record!(Evidence {
    checks:Vec<Check>, probe:Option<Probe>, registry:String, policy:Option<String>
});
impl Evidence {
    pub fn passed(&self) -> bool {
        self.status() == Status::Passed
    }
    pub fn status(&self) -> Status {
        if self.checks.iter().any(|c| c.status == Status::Failed) {
            Status::Failed
        } else if self.checks.is_empty()
            || self.checks.iter().any(|c| c.status == Status::Inconclusive)
        {
            Status::Inconclusive
        } else {
            Status::Passed
        }
    }
}

/// Exact modules for a trusted fixture writer. Unknown names have no default.
pub fn source(surface: &str, policy: &str) -> Option<&'static str> {
    match (surface, policy) {
        ("cart", "before") => Some(include_str!("../../../fixtures/shipping/before/cart.ts")),
        ("cart", "after") => Some(include_str!("../../../fixtures/shipping/after/cart.ts")),
        ("quote", "before") => Some(include_str!("../../../fixtures/shipping/before/quote.ts")),
        ("quote", "after") => Some(include_str!("../../../fixtures/shipping/after/quote.ts")),
        _ => None,
    }
}
fn sha(data: impl AsRef<[u8]>) -> String {
    use std::fmt::Write;
    let mut text = String::with_capacity(64);
    for byte in Sha256::digest(data.as_ref()) {
        write!(&mut text, "{byte:02x}").expect("write string");
    }
    text
}

pub fn registry_digest() -> String {
    runner::digest().unwrap_or_else(|_| sha("unavailable"))
}

const IDS: [&str; 6] = [
    "cart-unit",
    "quote-unit",
    "fixture-unit",
    "shipping-parity",
    "shipping-policy",
    "fixture-combined",
];

fn unit(root: &Path, id: &str, modules: &Modules) -> Result<(Status, &'static str, String)> {
    let points = [(0, 0), (9999, 0), (10000, 0), (11000, 500)];
    let (rows, digest) = modules.run(root, id, &points)?;
    let valid = rows
        .iter()
        .zip([false, false, true, true])
        .all(|((cart, quote), free)| {
            cart.is_none_or(|v| v == free) && quote.is_none_or(|v| v == if free { 0 } else { 800 })
        });
    if valid {
        Ok((
            Status::Passed,
            "Four independent boundary checks passed",
            digest,
        ))
    } else {
        Ok((Status::Failed, "Independent boundary failure", digest))
    }
}

fn run(
    root: &Path,
    id: &str,
    policy: Option<&str>,
    probe: &mut Option<Probe>,
) -> Result<(Status, &'static str, String)> {
    let modules = Modules::read(root, id)?;
    if id.ends_with("-unit") {
        return unit(root, id, &modules);
    }
    let (result, digest) = probe::collect(root, id, policy, &modules)?;
    if probe.as_ref().is_some_and(|p| *p != result) {
        return Err("Observation changed across gates");
    }
    let verdict = if id != "shipping-policy" && result.first.is_some() {
        (Status::Failed, "Cart and quote disagree")
    } else if id == "shipping-parity" {
        (Status::Passed, "Cart and quote agree")
    } else if policy.is_none() {
        (
            Status::Inconclusive,
            "Shipping policy requires an owner decision",
        )
    } else if result.first_policy.is_some() {
        (Status::Failed, "Approved shipping policy violated")
    } else {
        (Status::Passed, "Both surfaces match the approved policy")
    };
    *probe = Some(result);
    Ok((verdict.0, verdict.1, digest))
}

/// Each ID is a required gate. Unrecognized values never become evidence text.
/// The caller binds the returned receipt to the selected commits and rule revision.
pub fn evaluate(root: &Path, ids: &[String], policy: Option<&str>) -> Evidence {
    let registry = runner::digest();
    let valid_policy = matches!(policy, None | Some("before" | "after"));
    let mut evidence = Evidence {
        registry: registry.clone().unwrap_or_else(|_| sha("unavailable")),
        policy: policy.filter(|_| valid_policy).map(str::to_owned),
        checks: vec![],
        probe: None,
    };
    let mut seen = std::collections::BTreeSet::new();
    if !valid_policy
        || ids.is_empty()
        || ids.len() > IDS.len()
        || !ids
            .iter()
            .all(|id| IDS.contains(&id.as_str()) && seen.insert(id))
    {
        evidence.checks.push(Check {
            id: "registry".into(),
            status: Status::Inconclusive,
            detail: "Invalid check set or policy".into(),
            digest: sha("invalid"),
            duration_ms: 0,
        });
        return evidence;
    }
    for id in ids {
        let start = Instant::now();
        let (status, detail, script) = registry
            .as_ref()
            .map_err(|e| *e)
            .and_then(|_| run(root, id, policy, &mut evidence.probe))
            .unwrap_or_else(|reason| (Status::Inconclusive, reason, String::new()));
        let digest =
            sha(
                serde_json::to_vec(&(&evidence.registry, id, policy, script, status, detail))
                    .expect("typed evidence"),
            );
        evidence.checks.push(Check {
            id: id.clone(),
            status,
            detail: detail.into(),
            digest,
            duration_ms: start.elapsed().as_millis().try_into().unwrap_or(u32::MAX),
        });
    }
    evidence
}
