use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};
use std::{borrow::Cow, num::NonZeroU32};

// IDs are opaque, case-sensitive ASCII. No path or whitespace syntax.
macro_rules! identifiers {
    ($($name:ident),+ $(,)?) => {$(
        #[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String")]
        pub struct $name(String);

        impl TryFrom<String> for $name {
            type Error = &'static str;

            fn try_from(value: String) -> Result<Self, Self::Error> {
                if (1..=64).contains(&value.len())
                    && value.as_bytes()[0].is_ascii_alphanumeric()
                    && value.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                { Ok(Self(value)) } else { Err(concat!("invalid ", stringify!($name))) }
            }
        }

        impl $name {
            pub fn as_str(&self) -> &str { &self.0 }
        }

        impl JsonSchema for $name {
            fn schema_name() -> Cow<'static, str> { stringify!($name).into() }

            fn json_schema(_: &mut SchemaGenerator) -> Schema {
                json_schema!({"type":"string","pattern":"^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$"})
            }
        }
    )+};
}

identifiers!(
    ProjectId,
    PlanId,
    TaskId,
    AgentId,
    RunId,
    CandidateId,
    RequestId,
    MutationKey,
    UsageId,
);

macro_rules! ordinal {
    ($name:ident) => {
        #[derive(
            Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize,
        )]
        #[serde(transparent)]
        pub struct $name(NonZeroU32);
        impl JsonSchema for $name {
            fn schema_name() -> Cow<'static, str> { stringify!($name).into() }
            fn json_schema(_: &mut SchemaGenerator) -> Schema {
                json_schema!({"type":"integer","minimum":1,"maximum":4294967295u32})
            }
        }
        impl $name {
            pub const FIRST: Self = Self(NonZeroU32::MIN);
            pub fn new(n: u32) -> Option<Self> {
                NonZeroU32::new(n).map(Self)
            }
            pub fn get(self) -> u32 {
                self.0.get()
            }
            pub fn next(self) -> Option<Self> {
                self.get()
                    .checked_add(1)
                    .and_then(NonZeroU32::new)
                    .map(Self)
            }
        }
    };
}
ordinal!(Revision);
ordinal!(Generation);

// The entire 19-digit range fits in u64. JSON numbers cannot preserve it in JS.
macro_rules! decimal {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(u64);

        impl TryFrom<String> for $name {
            type Error = &'static str;

            fn try_from(value: String) -> Result<Self, Self::Error> {
                if value.len() > 19 || (value.starts_with('0') && value.len() > 1)
                    || !value.bytes().all(|ch| ch.is_ascii_digit()) {
                    return Err("invalid unsigned decimal");
                }
                value.parse().map(Self).map_err(|_| "invalid unsigned decimal")
            }
        }

        impl From<$name> for String {
            fn from(n: $name) -> Self { n.0.to_string() }
        }

        impl $name {
            pub const ZERO: Self = Self(0);
            pub fn get(self) -> u64 { self.0 }
            pub fn checked_add(self, rhs: Self) -> Option<Self> {
                self.0.checked_add(rhs.0).filter(|n| *n < 10_000_000_000_000_000_000).map(Self)
            }
        }

        impl JsonSchema for $name {
            fn schema_name() -> Cow<'static, str> { stringify!($name).into() }
            fn json_schema(_: &mut SchemaGenerator) -> Schema {
                json_schema!({"type":"string","pattern":"^(0|[1-9][0-9]{0,18})$"})
            }
        }
    }
}
decimal!(Sequence);
impl Default for Sequence {
    fn default() -> Self {
        Self::ZERO
    }
}
impl Sequence {
    pub fn next(self) -> Option<Self> {
        self.checked_add(Self(1))
    }
}
decimal!(TokenCount);
decimal!(MicroUnits);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CostBasis {
    Estimate,
    Confirmed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Cost {
    pub basis: CostBasis,
    pub amount_micros: MicroUnits,
    pub currency: Currency,
    pub source: UsageId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct Currency(String);

impl TryFrom<String> for Currency {
    type Error = &'static str;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        if value.len() == 3 && value.bytes().all(|c| c.is_ascii_uppercase()) {
            Ok(Self(value))
        } else {
            Err("expected a three-letter currency code")
        }
    }
}
impl Currency {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl JsonSchema for Currency {
    fn schema_name() -> Cow<'static, str> {
        "Currency".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({"type":"string","pattern":"^[A-Z]{3}$"})
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Failure {
    VersionMismatch,
    Unauthorized,
    InvalidParams,
    StaleRevision,
    ScopeBusy,
    BudgetUnknown,
    LimitReached,
    ProviderUnavailable,
    CheckInconclusive,
    CandidateStale,
    KeyConflict,
    ResyncRequired,
    Interrupted,
    Timeout,
    Internal,
}
