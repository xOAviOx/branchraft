//! Claude Code stream-json. Assistant messages are activity, never a second
//! bill on top of the cumulative result.
use crate::stream::{Counts, Decoder, Issue, Parsed, problem};
use branchraft_domain::{UsageId, meter::Reading};
use branchraft_runtime::{Event, Hold, InvalidRecord as Bad};
use serde::{Deserialize, de::IgnoredAny};
use serde_json::value::RawValue;

#[derive(Deserialize)]
struct Rate {
    status: String,
}
#[derive(Deserialize)]
struct Response {
    id: UsageId,
    usage: Option<Counts>,
}

#[derive(Deserialize)]
struct Record<'a> {
    #[serde(rename = "type")]
    kind: String,
    subtype: Option<String>,
    session_id: Option<UsageId>,
    uuid: Option<UsageId>,
    is_error: Option<bool>,
    error: Option<Issue>,
    code: Option<String>,
    usage: Option<Counts>,
    #[serde(borrow)]
    total_cost_usd: Option<&'a RawValue>,
    #[serde(borrow)]
    message: Option<&'a RawValue>,
    #[serde(default)]
    permission_denials: Vec<IgnoredAny>,
    rate_limit_info: Option<Rate>,
}

/// Decimal dollars to integer micros. Round once, half up. No f64 conversion.
fn micros(raw: &RawValue) -> Result<u64, Bad> {
    let s = raw.get();
    if s.len() > 36 || s.starts_with('-') {
        return Err(Bad);
    }
    let (value, exp) = match s.split_once(['e', 'E']) {
        Some((v, e)) => (v, e.parse::<i32>().map_err(|_| Bad)?),
        None => (s, 0),
    };
    let (units, fraction) = value.split_once('.').unwrap_or((value, ""));
    let digits = format!("{units}{fraction}")
        .parse::<u128>()
        .map_err(|_| Bad)?;
    let scale = exp
        .checked_add(6)
        .and_then(|v| v.checked_sub(fraction.len() as i32))
        .ok_or(Bad)?;
    let n = if scale >= 0 {
        digits
            .checked_mul(10u128.checked_pow(scale as u32).ok_or(Bad)?)
            .ok_or(Bad)?
    } else if let Some(div) = 10u128.checked_pow(scale.unsigned_abs()) {
        digits / div + u128::from(digits % div >= div / 2)
    } else {
        0
    };
    i64::try_from(n).map(|n| n as u64).map_err(|_| Bad)
}

pub(crate) fn parse(d: &mut Decoder, line: &[u8]) -> Parsed {
    let r: Record<'_> = serde_json::from_slice(line).map_err(|_| Bad)?;
    if let (Some(actual), Some(expected)) = (&r.session_id, &d.session)
        && actual != expected
    {
        return Err(Bad);
    }
    let issue = r
        .error
        .as_ref()
        .and_then(|e| e.code.as_deref().or(e.kind.as_deref()))
        .or(r.code.as_deref());
    let event = match r.kind.as_str() {
        "system" if r.subtype.as_deref() == Some("init") => {
            return d.begin(r.session_id.ok_or(Bad)?);
        }
        "assistant" => {
            if r.error.is_some() || issue.is_some() {
                return Ok(vec![problem(issue)]);
            }
            // A normal cumulative result supersedes all assistant snapshots.
            // If the stream is interrupted, keep the latest one per response.
            if let Some(raw) = r.message {
                let message: Response = serde_json::from_str(raw.get()).map_err(|_| Bad)?;
                if let Some(counts) = message.usage {
                    let sample = branchraft_runtime::Usage {
                        id: message.id,
                        source: d.provider.source(),
                        basis: branchraft_domain::meter::Basis::Delta,
                        reading: Reading {
                            tokens: Some(counts.tokens(d.provider)?),
                            estimate_usd_micros: None,
                        },
                    };
                    if let Some(earlier) = d.fragments.iter_mut().find(|s| s.id == sample.id) {
                        *earlier = sample;
                    } else if d.fragments.len() < 100 {
                        d.fragments.push(sample);
                    } else {
                        return Err(Bad);
                    }
                }
            }
            Event::Message
        }
        "user" | "stream_event" | "tool_progress" | "system" => Event::Activity,
        "error" => problem(issue),
        "rate_limit_event" => match r.rate_limit_info.ok_or(Bad)?.status.as_str() {
            "rejected" => Event::Waiting(Hold::Quota),
            "allowed" | "allowed_warning" => Event::Activity,
            _ => return Err(Bad),
        },
        "result" => {
            let mut events = vec![];
            let reading = Reading {
                tokens: r.usage.map(|t| t.tokens(d.provider)).transpose()?,
                estimate_usd_micros: r.total_cost_usd.map(micros).transpose()?,
            };
            if reading != Reading::default() {
                let id = r
                    .uuid
                    .unwrap_or_else(|| "result_1".to_string().try_into().unwrap());
                events.push(d.usage(id, reading)?);
            }
            let terminal = if !r.permission_denials.is_empty() {
                Event::Waiting(Hold::Permission)
            } else if r.error.is_some()
                || issue.is_some()
                || r.is_error == Some(true)
                || r.subtype.as_deref() != Some("success")
            {
                problem(issue.or(r.subtype.as_deref()))
            } else if r.is_error == Some(false) {
                Event::Result(true)
            } else {
                return Err(Bad);
            };
            events.push(terminal);
            return Ok(events);
        }
        _ => return Err(Bad),
    };
    Ok(vec![event])
}
