//! Closed data shared by the scheduler, durable ledger and paired clients.
use crate::{AgentId, Currency, MicroUnits, RunId, TaskId, TokenCount, UsageId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

macro_rules! record {
    ($name:ident {$($field:ident: $t:ty),* $(,)?}) => {
        #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
        #[serde(deny_unknown_fields,rename_all="camelCase")]
        pub struct $name { $(pub $field:$t,)* }
    };
}
macro_rules! choices {
    ($name:ident {$($value:ident),*}) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
        #[serde(rename_all="snake_case")]
        pub enum $name { $($value,)* }
    };
}
choices!(Policy {
    Economy,
    Balanced,
    Quality
});
choices!(Capability {
    Structured,
    Tools,
    Resume
});
choices!(Account {
    Fixture,
    Subscription,
    Metered
});
choices!(Outcome {
    Active,
    Frozen,
    Accepted,
    Failed,
    Abandoned,
    Cancelled,
    Quota,
    Interrupted
});
choices!(Reason {
    Disabled,
    Incompatible,
    Capacity,
    Quota,
    Untrusted,
    Unauthorized,
    ExternalInference,
    AccountUnconfirmed,
    ContextUnknown,
    ContextTooSmall,
    MissingCapability,
    UnknownPrice,
    UnknownBound,
    OverBudget
});
choices!(Selection {
    Ranked,
    Pinned,
    OverrideIneligible,
    NoEligibleProfile
});
choices!(Basis {
    History,
    RateCard,
    Unknown
});
record!(Volume {
    input: u32,
    cached: u32,
    cache_write: u32,
    output: u32
});
record!(Preference {
    policy:Policy,
    pin:Option<UsageId>,
    cap_usd_micros:Option<MicroUnits>,
    context:u32,
    requires:Vec<Capability>,
    predicted:Volume,
});
impl Default for Preference {
    fn default() -> Self {
        Self {
            policy: Policy::Balanced,
            pin: None,
            cap_usd_micros: None,
            context: 4096,
            requires: vec![Capability::Structured, Capability::Tools],
            predicted: Volume {
                input: 1000,
                cached: 0,
                cache_write: 0,
                output: 0,
            },
        }
    }
}
record!(Rates{
    version:String, effective:String, source:String, currency:Currency,
    input:u32, cached:Option<u32>, cache_write:Option<u32>, output:u32
});
record!(Profile{
    id:UsageId,provider:String,model:String,cli_version:String,mode:String,
    enabled:bool,available:bool,trusted:bool,authorized:bool,account:Account,
    account_confirmed:bool, metered_fallback:bool,capacity:u16,context:Option<u32>,
    capabilities:Vec<Capability>, prior_ppm:Option<u32>,median_seconds:Option<u32>,
    bound_usd_micros:Option<MicroUnits>,rates:Option<Rates>
});
record!(Weights {
    quality: u8,
    cost: u8,
    speed: u8
});
record!(Scores {
    quality: u32,
    cost: u32,
    speed: u32,
    total: u32
});
record!(Ranked{
    profile:Profile, samples:u16, provisional:bool, predicted_usd_micros:Option<MicroUnits>,
    prediction:Basis, median_seconds:Option<u32>, scores:Scores
});
record!(Excluded {
    profile: UsageId,
    reason: Reason
});
record!(Decision{
    task:TaskId,class:String,version:String, preference:Preference,weights:Weights,
    reference_usd_micros:MicroUnits,target_seconds:u32,ranked:Vec<Ranked>,
    excluded:Vec<Excluded>,selected:Option<UsageId>,selection:Selection
});

record!(Charge{
    source:UsageId, reference:UsageId, run:Option<RunId>, currency:Currency,
    amount_micros:MicroUnits, corrects:Option<UsageId>
});
record!(Interval {
    from: u32,
    until: u32
});
impl Default for Interval {
    fn default() -> Self {
        Self {
            from: 0,
            until: u32::MAX,
        }
    }
}
record!(Observation{
    records:u16, source:Option<String>, input:Option<TokenCount>, cached:Option<TokenCount>,
    cache_write:Option<TokenCount>,output:Option<TokenCount>, reasoning:Option<TokenCount>,
    incomplete:bool, estimate_usd_micros:Option<MicroUnits>,estimate_source:Option<String>
});
record!(Attempt{
    task:TaskId,agent:AgentId,run:RunId,profile:UsageId,provider:String,model:String,
    mode:String,class:String,attempt:u32,review:bool,outcome:Outcome,
    started:u32,elapsed_seconds:Option<u32>,queue_seconds:Option<u32>,human_decisions:u32,
    usage:Observation
});
record!(Money {
    currency: Currency,
    micros: MicroUnits
});
record!(Spend{
    missing:u32, partial:u32, known:Vec<Money>, actual:Option<Money>,
    estimated_usd_micros:Option<MicroUnits>, missing_estimates:u32
});
record!(Productivity{
    assigned:u32,attempts:u32,accepted:u32,first_pass:u32,failed:u32,abandoned:u32,repairs:u32,
    reviews:u32,human_decisions:u32,median_elapsed_seconds:Option<u32>,median_queue_seconds:Option<u32>,
    spend:Spend, accepted_spend:Spend,abandoned_spend:Spend,cost_per_accepted:Option<Money>
});
record!(Breakdown {
    agent: AgentId,
    profile: UsageId,
    class: String,
    provider: String,
    model: String,
    mode: String,
    metrics: Productivity
});
record!(Report{
    period:Interval, totals:Productivity, by_agent:Vec<Breakdown>, attempts:Vec<Attempt>,
    charges:Vec<Charge>, unallocated:Vec<Money>
});
