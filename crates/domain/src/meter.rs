//! Private measured usage. Only aggregate amounts cross the client boundary.
use crate::UsageId;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Fixture,
    CodexShim,
    ClaudeShim,
}
impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Self::Fixture => "fixture",
            Self::CodexShim => "codex_shim",
            Self::ClaudeShim => "claude_shim",
        }
    }
}

/// Input includes both cache buckets. Output includes reasoning when reported.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tokens {
    pub input: u64,
    pub cached: u64,
    pub cache_write: u64,
    pub output: u64,
    pub reasoning: Option<u64>,
}
impl Tokens {
    pub fn valid(self) -> bool {
        self.cached
            .checked_add(self.cache_write)
            .is_some_and(|n| n <= self.input)
            && self.reasoning.is_none_or(|n| n <= self.output)
            && self.input <= i64::MAX as u64
            && self.output <= i64::MAX as u64
    }
    pub fn uncached(self) -> Option<u64> {
        self.input
            .checked_sub(self.cached)?
            .checked_sub(self.cache_write)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reading {
    pub tokens: Option<Tokens>,
    pub estimate_usd_micros: Option<u64>,
}

impl Reading {
    pub fn zero() -> Self {
        Self {
            tokens: Some(Tokens {
                reasoning: Some(0),
                ..Tokens::default()
            }),
            estimate_usd_micros: Some(0),
        }
    }
    pub fn valid(self) -> bool {
        self.tokens.is_none_or(Tokens::valid)
            && self
                .estimate_usd_micros
                .is_none_or(|n| n <= i64::MAX as u64)
    }

    /// Missing coverage stays unknown. A decreasing cumulative counter or
    /// overflow invalidates the sample instead of manufacturing a zero.
    fn combine(self, other: Self, op: fn(u64, u64) -> Option<u64>) -> Option<Self> {
        let optional = |a, b| match (a, b) {
            (Some(x), Some(y)) => op(x, y).map(Some),
            _ => Some(None),
        };
        let tokens = match (self.tokens, other.tokens) {
            (Some(a), Some(b)) => Some(Tokens {
                input: op(a.input, b.input)?,
                cached: op(a.cached, b.cached)?,
                cache_write: op(a.cache_write, b.cache_write)?,
                output: op(a.output, b.output)?,
                reasoning: optional(a.reasoning, b.reasoning)?,
            }),
            _ => None,
        };
        let result = Self {
            tokens,
            estimate_usd_micros: optional(self.estimate_usd_micros, other.estimate_usd_micros)?,
        };
        result.valid().then_some(result)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    Delta,
    Cumulative {
        session: UsageId,
        baseline: Option<Reading>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usage {
    pub id: UsageId,
    pub source: Source,
    pub basis: Basis,
    pub reading: Reading,
}

/// One run has a single source and accounting basis. Deduplicate before
/// checking progress so an exact retry of an older snapshot is harmless.
pub fn allocation(samples: &[Usage]) -> Option<Reading> {
    let Some(first) = samples.first() else {
        return Some(Reading::default());
    };
    let mut seen = std::collections::HashMap::new();
    let mut total = Reading::zero();
    let mut previous = Reading::default();
    let mut last_reasoning = None;
    for sample in samples {
        if sample.basis != first.basis || sample.source != first.source || !sample.reading.valid() {
            return None;
        }
        if let Some(prior) = seen.insert(&sample.id, sample) {
            if prior != sample {
                return None;
            }
            continue;
        }
        match &sample.basis {
            Basis::Delta => total = total.combine(sample.reading, u64::checked_add)?,
            Basis::Cumulative { baseline, .. } => {
                // Validate each series against its last known observation.
                // Never impute a missing field in the reported allocation.
                let reading = sample.reading;
                reading.combine(previous, u64::checked_sub)?;
                if let Some(tokens) = reading.tokens {
                    if let Some(n) = tokens.reasoning {
                        if last_reasoning.is_some_and(|prior| n < prior) {
                            return None;
                        }
                        last_reasoning = Some(n);
                    }
                    previous.tokens = Some(tokens);
                }
                if reading.estimate_usd_micros.is_some() {
                    previous.estimate_usd_micros = reading.estimate_usd_micros;
                }
                total = match baseline {
                    Some(b) if b.valid() => sample.reading.combine(*b, u64::checked_sub)?,
                    Some(_) => return None,
                    None => Reading::default(),
                };
            }
        }
    }
    Some(total)
}
