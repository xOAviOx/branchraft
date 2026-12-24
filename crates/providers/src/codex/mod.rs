//! One structured Codex exec turn. Never retain message text or tool payloads.
use crate::stream::{Counts, Decoder, Issue, Parsed, problem};
use branchraft_domain::{UsageId, meter::Reading};
use branchraft_runtime::{Event, InvalidRecord as Bad};
use serde::Deserialize;

#[derive(Deserialize)]
struct Item {
    #[serde(rename = "type")]
    kind: String,
}
#[derive(Deserialize)]
struct Record {
    #[serde(rename = "type")]
    kind: String,
    thread_id: Option<UsageId>,
    id: Option<UsageId>,
    turn_id: Option<UsageId>,
    code: Option<String>,
    item: Option<Item>,
    error: Option<Issue>,
    usage: Option<Counts>,
}

pub(crate) fn parse(d: &mut Decoder, line: &[u8]) -> Parsed {
    let r: Record = serde_json::from_slice(line).map_err(|_| Bad)?;
    if let (Some(actual), Some(expected)) = (&r.thread_id, &d.session)
        && actual != expected
    {
        return Err(Bad);
    }
    let event = match r.kind.as_str() {
        "thread.started" => return d.begin(r.thread_id.ok_or(Bad)?),
        "turn.started" if !d.turn => {
            d.turn = true;
            Event::Activity
        }
        "item.started" | "item.updated" | "item.completed" if d.turn => {
            let item = r.item.ok_or(Bad)?;
            match item.kind.as_str() {
                "agent_message" if r.kind == "item.completed" => Event::Message,
                "error" => Event::Failure,
                "approval_request" => problem(Some("approval_required")),
                _ => Event::Activity,
            }
        }
        "turn.completed" | "turn.failed" | "error" => {
            let mut events = vec![];
            if let Some(counts) = r.usage {
                // Some CLI versions do not emit a turn ID. Each managed
                // process is scoped to one turn and a distinct run ID.
                let id = r
                    .turn_id
                    .or(r.id)
                    .unwrap_or_else(|| "turn_1".to_owned().try_into().unwrap());
                events.push(d.usage(
                    id,
                    Reading {
                        tokens: Some(counts.tokens(d.provider)?),
                        estimate_usd_micros: None,
                    },
                )?);
            }
            let issue = r
                .error
                .as_ref()
                .and_then(|e| e.code.as_deref().or(e.kind.as_deref()))
                .or(r.code.as_deref());
            if r.kind == "turn.completed" && r.error.is_none() && issue.is_none() {
                if !d.turn {
                    return Err(Bad);
                }
                events.push(Event::Result(true));
            } else {
                events.push(problem(issue));
            }
            return Ok(events);
        }
        _ => return Err(Bad),
    };
    Ok(vec![event])
}
