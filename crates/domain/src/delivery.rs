//! Paired-owner actions. No client-supplied command, path, ref or check results.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ShippingPolicy {
    Before,
    After,
}
impl ShippingPolicy {
    pub fn label(self) -> &'static str {
        match self {
            Self::Before => "before",
            Self::After => "after",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, tag = "op", rename_all = "snake_case")]
pub enum DeliveryAction {
    Inspect,
    Initialize,
    Sample,
    Verify,
    Choose {
        policy: ShippingPolicy,
        candidate: String,
        digest: String,
    },
    Repair {
        candidate: String,
        digest: String,
    },
    Approve {
        candidate: String,
        digest: String,
    },
    Promote {
        candidate: String,
        digest: String,
    },
    Automation {
        enabled: bool,
    },
    Automate {
        candidate: String,
        digest: String,
    },
}
macro_rules! record {
    ($name:ident {$($field:ident: $t:ty),* $(,)?}) => {
        #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
        #[serde(deny_unknown_fields,rename_all="camelCase")]
        pub struct $name { $(pub $field:$t,)* }
    };
}
record!(CheckResult {
    name: String,
    status: String,
    detail: String
});
record!(Proof {
    candidate:String,digest:String,head:String,oid:String,state:String,diff:String,
    checks:Vec<CheckResult>,cases:u32,disagreements:u32,cart_failures:Option<u32>,
    quote_failures:Option<u32>,witness:Option<String>,reason:String,
});
record!(DeliveryView {
    target:String,head:Option<String>,policy:Option<ShippingPolicy>,policy_revision:u32,
    proof:Option<Proof>,paused:bool,automation:bool,
});
