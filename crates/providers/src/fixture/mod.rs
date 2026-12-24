//! Typed allowlist for the trusted, locally built fixture executable.
//! The synthetic stream dialects exercise normalization, not live compatibility.
use branchraft_runtime::{
    Adapter, Capabilities, Error, Event, Hold, InvalidRecord, Launch, Mode, Parser, Result, Usage,
};
use serde::Deserialize;
use std::{
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scenario {
    Normal,
    Split,
    Codex,
    Claude,
    Permission,
    Quota,
    Malformed,
    Oversized,
    Partial,
    Missing,
    Error,
    Nonzero,
    Diagnostics,
    Timeout,
    Interrupted,
    Scope,
    Shipping,
}
impl Scenario {
    fn arg(self) -> &'static str {
        match self {
            Self::Normal => "ok",
            Self::Split => "split",
            Self::Codex => "codex",
            Self::Claude => "claude",
            Self::Permission => "attention",
            Self::Quota => "limit",
            Self::Malformed => "malformed",
            Self::Oversized => "oversized",
            Self::Partial => "partial",
            Self::Missing => "missing",
            Self::Error => "error",
            Self::Nonzero => "nonzero",
            Self::Diagnostics => "stderr",
            Self::Timeout => "timeout",
            Self::Interrupted => "interrupted",
            Self::Scope => "scope",
            Self::Shipping => "shipping",
        }
    }
}

pub struct Fixture {
    binary: PathBuf,
    scenario: Scenario,
    guarded: bool,
}

impl Fixture {
    /// Only the daemon uses this mode. The fixture must hold its scratch
    /// lease and cannot run the descendant stress scenario.
    pub fn guarded(binary: &Path) -> Result<Self> {
        let mut profile = Self::approved(binary, Scenario::Normal)?;
        profile.guarded = true;
        Ok(profile)
    }
    /// The daemon supplies the trusted installation path, never a workspace,
    /// PATH lookup, user prompt or wire argument.
    pub fn approved(binary: &Path, scenario: Scenario) -> Result<Self> {
        if !binary.is_absolute()
            || binary.is_symlink()
            || binary.file_name().and_then(|s| s.to_str()) != Some("branchraft-fixture-cli")
        {
            return Err(Error::Profile);
        }
        let binary = binary.canonicalize().map_err(|_| Error::Profile)?;
        let profile = Self {
            binary,
            scenario,
            guarded: false,
        };
        profile.probe()?;
        Ok(profile)
    }
}

impl Adapter for Fixture {
    fn probe(&self) -> Result<()> {
        let m = self.binary.symlink_metadata().map_err(|_| Error::Profile)?;
        if !m.is_file() || m.permissions().mode() & 0o111 == 0 {
            return Err(Error::Profile);
        }
        Ok(())
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            interactive: self.scenario == Scenario::Normal,
            managed: true,
            resume: false,
        }
    }
    fn prepare(&self, mode: Mode) -> Result<Launch> {
        let executable = self.binary.clone();
        match mode {
            Mode::Interactive(_) if self.capabilities().interactive => Ok(Launch {
                executable,
                args: vec![if self.guarded { "owned-tty" } else { "tty" }.into()],
                stdin: None,
                parser: None,
            }),
            Mode::Interactive(_) => Err(Error::Profile),
            Mode::Managed => Ok(Launch {
                executable,
                args: vec![
                    if self.guarded { "owned-job" } else { "job" }.into(),
                    self.scenario.arg().into(),
                ],
                stdin: None,
                parser: Some(Box::new(Decoder(self.scenario))),
            }),
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "type")]
enum Record {
    #[serde(rename = "started")]
    Started,
    #[serde(rename = "activity")]
    Activity,
    #[serde(rename = "waiting")]
    Waiting { reason: String },
    #[serde(rename = "usage")]
    Usage { id: String, input: u64, output: u64 },
    #[serde(rename = "failure")]
    Failure,
    #[serde(rename = "message")]
    Message { code: String },
    #[serde(rename = "result")]
    Result {
        ok: Option<bool>,
        subtype: Option<String>,
        is_error: Option<bool>,
        uuid: Option<String>,
        usage: Option<Totals>,
    },
    #[serde(rename = "thread.started")]
    Thread { thread_id: String },
    #[serde(rename = "item.completed")]
    Item,
    #[serde(rename = "turn.completed")]
    Turn { id: String, usage: Totals },
    #[serde(rename = "system")]
    System { subtype: String, session_id: String },
    #[serde(rename = "assistant")]
    Assistant,
}

#[derive(Deserialize)]
struct Totals {
    input_tokens: u64,
    output_tokens: u64,
    #[serde(default)]
    cached_input_tokens: u64,
}

fn usage(id: String, t: Totals) -> std::result::Result<Event, InvalidRecord> {
    if t.cached_input_tokens > t.input_tokens {
        return Err(InvalidRecord);
    }
    Ok(Event::Usage(Usage {
        id: id.try_into().map_err(|_| InvalidRecord)?,
        source: branchraft_domain::meter::Source::Fixture,
        basis: branchraft_domain::meter::Basis::Delta,
        reading: branchraft_domain::meter::Reading {
            tokens: Some(branchraft_domain::meter::Tokens {
                input: t.input_tokens,
                cached: t.cached_input_tokens,
                output: t.output_tokens,
                ..Default::default()
            }),
            estimate_usd_micros: None,
        },
    }))
}

struct Decoder(Scenario);
impl Parser for Decoder {
    fn parse(&mut self, line: &[u8]) -> std::result::Result<Vec<Event>, InvalidRecord> {
        let record: Record = serde_json::from_slice(line).map_err(|_| InvalidRecord)?;
        let event = match self.0 {
            Scenario::Codex => match record {
                Record::Thread { thread_id } if !thread_id.is_empty() => Event::Started,
                Record::Item => Event::Activity,
                Record::Turn { id, usage: t } => {
                    return Ok(vec![usage(id, t)?, Event::Result(true)]);
                }
                _ => return Err(InvalidRecord),
            },
            Scenario::Claude => match record {
                Record::System {
                    subtype,
                    session_id,
                } if subtype == "init" && !session_id.is_empty() => Event::Started,
                Record::Assistant => Event::Activity,
                Record::Result {
                    subtype: Some(kind),
                    is_error: Some(false),
                    uuid: Some(id),
                    usage: Some(t),
                    ok: None,
                } if kind == "success" => return Ok(vec![usage(id, t)?, Event::Result(true)]),
                Record::Result {
                    is_error: Some(true),
                    ..
                } => Event::Failure,
                _ => return Err(InvalidRecord),
            },
            _ => match record {
                Record::Started => Event::Started,
                Record::Activity => Event::Activity,
                Record::Waiting { reason } => Event::Waiting(match reason.as_str() {
                    "permission" => Hold::Permission,
                    "quota" => Hold::Quota,
                    "authentication" => Hold::Authentication,
                    _ => return Err(InvalidRecord),
                }),
                Record::Usage { id, input, output } => usage(
                    id,
                    Totals {
                        input_tokens: input,
                        output_tokens: output,
                        cached_input_tokens: 0,
                    },
                )?,
                Record::Result {
                    ok: Some(ok),
                    subtype: None,
                    is_error: None,
                    uuid: None,
                    usage: None,
                } => Event::Result(ok),
                Record::Failure => Event::Failure,
                Record::Message { code } if code == "shipping_disagreement" => Event::Message,
                _ => return Err(InvalidRecord),
            },
        };
        Ok(vec![event])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malformed_or_ambiguous_records_fail_closed() {
        for line in [
            b"\xff".as_slice(),
            br#"{"type":"result","ok":true,"ok":false}"#,
            br#"{"type":"result","ok":true,"is_error":true}"#,
            br#"{"type":"result"}"#,
            br#"{"type":"turn.completed"}"#,
        ] {
            assert!(Decoder(Scenario::Normal).parse(line).is_err());
        }
        assert!(
            Decoder(Scenario::Claude)
                .parse(br#"{"type":"result","subtype":"success","is_error":false}"#)
                .is_err()
        );
        assert!(Decoder(Scenario::Codex).parse(br#"{"type":"turn.completed","id":"t","usage":{"input_tokens":1,"output_tokens":1,"cached_input_tokens":2}}"#).is_err());
    }
}
