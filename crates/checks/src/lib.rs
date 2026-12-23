//! Trusted offline checks. Only four exact reviewed shipping modules are executable.
//! Candidate bytes can select one of those modules, never supply code or arguments.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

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
        if self.checks.is_empty() || self.checks.iter().any(|c| c.status == Status::Inconclusive) {
            Status::Inconclusive
        } else if self.checks.iter().any(|c| c.status == Status::Failed) {
            Status::Failed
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
    sha(include_str!("lib.rs"))
}

/// Fail closed until a reviewed check definition is present.
pub fn evaluate(_root: &Path, _ids: &[String], _policy: Option<&str>) -> Evidence {
    Evidence {
        registry: registry_digest(),
        checks: vec![],
        probe: None,
        policy: None,
    }
}
