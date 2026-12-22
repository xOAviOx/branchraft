use crate::Shared;
pub use branchraft_domain::meter::Usage;
use std::io::{self, Read};

const MAX_LINE: usize = 64 * 1024;
const MAX_EVENTS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    Permission,
    Quota,
    Authentication,
}

/// Only normalized facts may enter this history. Never keep raw messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    ProviderSession {
        source: branchraft_domain::meter::Source,
        id: branchraft_domain::UsageId,
    },
    Started,
    Activity,
    Waiting(Hold),
    Message,
    Usage(Usage),
    Result(bool),
    Failure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// A structured report, never permission to approve or promote code.
    Reported,
    InteractiveExit,
    Held(Hold),
    Inconclusive,
    Failed,
    Interrupted,
}

#[derive(Debug)]
pub struct InvalidRecord;

pub trait Parser: Send {
    /// Optional measured fragments when EOF arrives without a final report.
    fn unfinished_usage(&mut self) -> Vec<Usage> {
        vec![]
    }
    fn parse(&mut self, line: &[u8]) -> Result<Vec<Event>, InvalidRecord>;
}

#[derive(Default)]
pub(super) struct Summary {
    pub events: Vec<Event>,
    invalid: bool,
    terminal: Option<Outcome>,
}

impl Summary {
    fn accept(&mut self, event: Event) {
        if self.invalid {
            return;
        }
        if self.terminal.is_some()
            || self.events.len() >= MAX_EVENTS
            || self.events.is_empty() != (event == Event::Started)
        {
            self.invalid = true;
            return;
        }
        match &event {
            Event::Result(ok) => {
                self.terminal = Some(if *ok {
                    Outcome::Reported
                } else {
                    Outcome::Failed
                })
            }
            Event::Waiting(reason) => self.terminal = Some(Outcome::Held(*reason)),
            Event::Failure => self.terminal = Some(Outcome::Failed),
            Event::Usage(u) => {
                if let Some(prior) = self
                    .events
                    .iter()
                    .find(|e| matches!(e,Event::Usage(v) if v.id==u.id))
                {
                    self.invalid = prior != &event;
                    return;
                }
            }
            _ => {}
        }
        self.events.push(event);
    }

    pub fn outcome(&self) -> Outcome {
        if self.invalid {
            Outcome::Inconclusive
        } else {
            self.terminal.unwrap_or(Outcome::Inconclusive)
        }
    }
}

/// Never use an unbounded read_line on untrusted stdout. After a bad record,
/// continue draining the pipe so the child can finish and be reaped.
pub(super) fn read(
    mut source: impl Read,
    mut parser: Box<dyn Parser>,
    shared: &Shared,
) -> io::Result<()> {
    let mut chunk = [0; 8192];
    let mut line = Vec::new();
    let mut invalid = false;
    let result = loop {
        let n = match source.read(&mut chunk) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => break Err(e),
            Ok(0) => break Ok(()),
            Ok(n) => n,
        };
        if invalid {
            continue;
        }
        for byte in &chunk[..n] {
            if *byte == b'\n' {
                let records = parser.parse(&line);
                let mut state = shared.lock();
                match records {
                    Ok(events) => {
                        for event in events {
                            state.stream.accept(event)
                        }
                    }
                    // Stop parsing immediately, but retain previously validated
                    // response counts before marking the stream inconclusive.
                    Err(_) => invalid = true,
                }
                invalid |= state.stream.invalid;
                line.clear();
                if invalid {
                    break;
                }
            } else if line.len() == MAX_LINE - 1 {
                invalid = true;
                break;
            } else {
                line.push(*byte)
            }
        }
    };
    let mut state = shared.lock();
    if state.stream.terminal.is_none() {
        for usage in parser.unfinished_usage() {
            state.stream.accept(Event::Usage(usage));
        }
    }
    state.stream.invalid |= invalid || !line.is_empty() || result.is_err();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uncertain_or_overfull_history_never_reports_success() {
        for events in [
            vec![Event::Result(true)],
            vec![Event::Started, Event::Result(true), Event::Result(true)],
            vec![
                Event::Started,
                Event::Waiting(Hold::Permission),
                Event::Result(true),
            ],
            vec![Event::Started, Event::Activity],
        ] {
            let mut summary = Summary::default();
            for e in events {
                summary.accept(e)
            }
            assert_eq!(summary.outcome(), Outcome::Inconclusive);
        }
        let mut summary = Summary::default();
        summary.accept(Event::Started);
        for _ in 0..MAX_EVENTS {
            summary.accept(Event::Activity)
        }
        summary.accept(Event::Result(true));
        assert_eq!(summary.events.len(), MAX_EVENTS);
        assert_eq!(summary.outcome(), Outcome::Inconclusive);
    }

    #[test]
    fn usage_ids_deduplicate_and_conflicting_totals_fail_closed() {
        let mut s = Summary::default();
        s.accept(Event::Started);
        let mut usage = Usage {
            id: "u".to_owned().try_into().unwrap(),
            source: branchraft_domain::meter::Source::Fixture,
            basis: branchraft_domain::meter::Basis::Delta,
            reading: branchraft_domain::meter::Reading {
                tokens: Some(branchraft_domain::meter::Tokens {
                    input: 2,
                    output: 1,
                    ..Default::default()
                }),
                estimate_usd_micros: None,
            },
        };
        for _ in 0..2 {
            s.accept(Event::Usage(usage.clone()))
        }
        assert_eq!(s.events.len(), 2);
        usage.reading.tokens.as_mut().unwrap().output = 7;
        s.accept(Event::Usage(usage));
        s.accept(Event::Result(true));
        assert_eq!(s.outcome(), Outcome::Inconclusive);
    }
}
