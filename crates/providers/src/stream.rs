//! Strict ordering and duplicate suppression. The runtime owns byte framing,
//! line limits, process status, and cancellation. No raw lines enter history.
use crate::{Provider, profile::Prior};
use branchraft_domain::{
    UsageId,
    meter::{Basis, Reading, Tokens, allocation},
};
use branchraft_runtime::{Event, Hold, InvalidRecord as Bad, Parser, Usage};
use serde::Deserialize;
use sha2::{Digest, Sha256};

pub(crate) type Parsed = Result<Vec<Event>, Bad>;

#[derive(Deserialize)]
pub(crate) struct Counts {
    pub input_tokens: u64,
    pub output_tokens: u64,
    #[serde(default)]
    pub cached_input_tokens: u64,
    pub reasoning_output_tokens: Option<u64>,
    #[serde(default)]
    pub cache_creation_input_tokens: u64,
    #[serde(default)]
    pub cache_read_input_tokens: u64,
}

impl Counts {
    pub fn tokens(self, provider: Provider) -> Result<Tokens, Bad> {
        let (input, cached, cache_write) = match provider {
            Provider::Codex
                if self.cache_creation_input_tokens == 0 && self.cache_read_input_tokens == 0 =>
            {
                (self.input_tokens, self.cached_input_tokens, 0)
            }
            Provider::Claude if self.cached_input_tokens == 0 => {
                let input = self
                    .input_tokens
                    .checked_add(self.cache_read_input_tokens)
                    .and_then(|v| v.checked_add(self.cache_creation_input_tokens))
                    .ok_or(Bad)?;
                (
                    input,
                    self.cache_read_input_tokens,
                    self.cache_creation_input_tokens,
                )
            }
            _ => return Err(Bad),
        };
        let tokens = Tokens {
            input,
            cached,
            cache_write,
            output: self.output_tokens,
            reasoning: self.reasoning_output_tokens,
        };
        tokens.valid().then_some(tokens).ok_or(Bad)
    }
}

#[derive(Deserialize)]
pub(crate) struct Issue {
    pub code: Option<String>,
    #[serde(rename = "type")]
    pub kind: Option<String>,
}

pub(crate) fn problem(code: Option<&str>) -> Event {
    match code {
        Some(
            "usage_limit_reached"
            | "rate_limit_error"
            | "rate_limit_exceeded"
            | "overloaded_error"
            | "error_max_budget_usd",
        ) => Event::Waiting(Hold::Quota),
        Some("authentication_failed" | "authentication_error" | "invalid_api_key") => {
            Event::Waiting(Hold::Authentication)
        }
        Some("permission_denied" | "permission_error" | "approval_required") => {
            Event::Waiting(Hold::Permission)
        }
        _ => Event::Failure,
    }
}

pub struct Decoder {
    pub(crate) provider: Provider,
    pub(crate) prior: Option<Prior>,
    pub(crate) session: Option<UsageId>,
    pub(crate) turn: bool,
    last: Option<[u8; 32]>,
    closed: bool,
    pub(crate) fragments: Vec<Usage>,
}

impl Decoder {
    pub fn new(provider: Provider) -> Self {
        Self::with_prior(provider, None)
    }
    pub(crate) fn with_prior(provider: Provider, prior: Option<Prior>) -> Self {
        Self {
            provider,
            prior,
            session: None,
            turn: false,
            last: None,
            closed: false,
            fragments: Vec::new(),
        }
    }
    pub(crate) fn begin(&mut self, id: UsageId) -> Parsed {
        if self.session.is_some() || self.prior.as_ref().is_some_and(|p| p.session != id) {
            return Err(Bad);
        }
        self.session = Some(id.clone());
        Ok(vec![
            Event::Started,
            Event::ProviderSession {
                source: self.provider.source(),
                id,
            },
        ])
    }
    pub(crate) fn usage(&self, id: UsageId, reading: Reading) -> Result<Event, Bad> {
        let basis = match self.provider {
            Provider::Codex => Basis::Delta,
            Provider::Claude => Basis::Cumulative {
                session: self.session.clone().ok_or(Bad)?,
                baseline: self
                    .prior
                    .as_ref()
                    .map_or(Some(Reading::zero()), |p| p.baseline),
            },
        };
        let sample = Usage {
            id,
            source: self.provider.source(),
            basis,
            reading,
        };
        allocation(std::slice::from_ref(&sample)).ok_or(Bad)?;
        Ok(Event::Usage(sample))
    }
}

impl Parser for Decoder {
    fn unfinished_usage(&mut self) -> Vec<Usage> {
        std::mem::take(&mut self.fragments)
    }
    fn parse(&mut self, line: &[u8]) -> Parsed {
        if line.is_empty() || line.len() >= 65536 {
            return Err(Bad);
        }
        let digest = Sha256::digest(line).into();
        if self.last == Some(digest) {
            return Ok(vec![]);
        }
        if self.closed {
            return Err(Bad);
        }
        let mut events = match self.provider {
            Provider::Codex => crate::codex::parse(self, line)?,
            Provider::Claude => crate::claude::parse(self, line)?,
        };
        if self.session.is_none() {
            // A launch can fail before a provider issues a session ID.
            if !matches!(events.as_slice(), [Event::Failure | Event::Waiting(_)]) {
                return Err(Bad);
            }
            events.insert(0, Event::Started);
        }
        self.closed = matches!(
            events.last(),
            Some(Event::Failure | Event::Result(_) | Event::Waiting(_))
        );
        if self.closed {
            if matches!(events.last(), Some(Event::Failure | Event::Waiting(_)))
                && !events.iter().any(|e| matches!(e, Event::Usage(_)))
            {
                let index = events.len() - 1;
                events.splice(
                    index..index,
                    self.unfinished_usage().into_iter().map(Event::Usage),
                );
            }
            self.fragments.clear();
        }
        self.last = Some(digest);
        Ok(events)
    }
}
