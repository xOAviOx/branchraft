# Local protocol v1

This contract connects editor, CLI and authenticated MCP bridge to the daemon. It is distinct from provider output and from the MCP wire protocol. Initial types live in `crates/wire`. Export JSON Schema and a strict TypeScript decoder. Write examples as golden fixtures before adding clients.

The [foundation](FOUNDATION.md) describes the original in-memory exercise. The [BR-04 daemon](DAEMON.md) implements the authenticated Unix transport, durable journal, project watch, agent records and terminal control for a single fixture project. Its [client examples](../fixtures/protocol/daemon.jsonl) use plan `fixture` revision 1. The example below uses the original in-memory plan. Method families describe the wider target. Check the negotiated capabilities before use.

For BR-04, `project.open` accepts `p1` with empty parameters. No caller-supplied filesystem paths are allowed. Use `term.focus` and `term.blur` to manage a viewer’s foreground lease, and `term.poll` for output or redraw. The fixture CLI pairs through a private disposable file. The BR-05 editor uses its own SecretStorage verifier. Workspace selection and live provider adapters remain future work.

[BR-07 coordination](PLANS.md) adds `plan.action` on paired CLI connections and `tool.call` only on run connections. The latter negotiate `reader` or `writer` through a single-use ticket. A run connection cannot switch to another method family. These v1 extensions use the `p1` fixture envelope and a separate internal project for Git-backed plans. Use plan status for their state. The original terminal snapshot and event stream remain separate. See the [closed action and response types](../crates/wire/src/coordination.rs), [shared valid frames](../fixtures/protocol/plans.jsonl) and [negative corpus](../fixtures/protocol/rejected.txt).

The BR-08 v1 capability `run.usage` is read-only and available to paired clients on `p1`. Supply the exact run and generation. The [shared frames](../fixtures/protocol/measured.jsonl) use a numeric record count and nullable decimal strings for token amounts and estimated USD micros. `incomplete` means the token allocation is missing or the run has not reached `exited` or `frozen`. A complete token allocation may still have an unknown estimate. Session IDs and raw observations stay private. MCP grants cannot call this method.

[BR-09 memory](MEMORY-GUIDE.md) extends the existing `plan.action` and `tool.call` v1 envelopes. The paired CLI owns `suggest`, `review_memory`, `decide`, `briefing`, `handoff` and `purge_preview`. The last two return a local Markdown string and inventory respectively. They accept no destination. MCP grants use `read_briefing` and `search_memory`. Only writers may also call `ack_briefing` and `propose_memory`. Page numbers start at one. Acknowledgement takes the run-bound digest and a mutation key. A writer heartbeat can return `briefing_required`. The stdio bridge can forward a warning via `notifications/message`. See [valid frames](../fixtures/protocol/memory.jsonl) and [denied shapes](../fixtures/protocol/rejected.txt).

[BR-10 routing](ROUTING-GUIDE.md) adds paired `plan.action` variants `route`, `configure`, `route_receipt`, `costs` and `charge` to v1. The [closed requests](../fixtures/protocol/routing.jsonl) use a typed preference, an opaque run ID or a half-open Unix seconds interval. `route` returns scores in millionths, the policy version, selected profile or null and reasons. `costs` returns the [project report](../crates/domain/src/accounting.rs). Money and measured token counts use decimal strings. Queue rows can report `route_held`. If a dispatch cannot proceed because of the route, a capped request maps to `budget_unknown` and an uncapped unavailable profile to `provider_unavailable`. No agent grant can set policy, read billing data or submit charges.

[Delivery commands](DELIVERY-GUIDE.md) use `plan.action` with `action: delivery` and a closed `command`. The [fixtures](../fixtures/protocol/delivery.jsonl) cover inspection, initialization, two reviewed sample workers, verification, policy choice, repair, candidate approval, local promotion and explicit automation. Responses include the exact diff and one typed proof. The trusted editor can use the paired method. Run grants still negotiate only `tool.call`, and no webview can supply a destination ref or arbitrary executable.

## Transport and identity

- Unix domain stream socket inside a short user-private runtime directory, mode 0600, parent 0700. Check directory ownership, socket type, symlinks, path length and peer UID. Fail safely if another server owns the address. No TCP listener.
- UTF-8 newline-delimited JSON. One object per line, 1 MiB hard maximum including newline, reject malformed UTF-8, duplicate fields, invalid IDs and unknown methods. Small terminal frames use base64 for arbitrary bytes and a separate sequence per run. Chunk at 16 KiB of raw bytes. Never write protocol logs to stdout.
- Client opens with `hello`, supported major versions and a host or run credential. Validate credentials and scope before serving requests. Negotiate one major and capabilities. Reject an incompatible version with `version_mismatch` and an actionable local update path. The editor holds the human credential outside the webview and provider environment. Bootstrap it via a human-approved local pairing step, store it in the OS credential store through the host, and never accept an identity selected by the caller alone. Issue a separate revocable run grant for each bridge.
- Opaque IDs are strings. UTC timestamps use RFC 3339. Store nanosecond durations internally if useful, send integer milliseconds. Encode potentially large counters and money in decimal strings to avoid JS precision loss.

## Example exchange after authentication

~~~jsonl
{"v":1,"id":"r19","method":"task.submit","project":"p1","key":"op_2","params":{"plan":"pl1","revision":3,"task":"t1"}}
{"v":1,"id":"r19","result":{"task":"t1","state":"queued","revision":4}}
{"v":1,"event":"task.changed","project":"p1","seq":"142","data":{"task":"t1","state":"queued","revision":4}}
~~~

A reply has exactly one of `result` and `error`. `id` correlates one request. `key` is a stable idempotency key for a durable mutation, distinct from the transport ID. Persist request digest and outcome scoped to project and authenticated principal. A retry with the same key and body returns the saved answer. Different body yields `key_conflict`. Creation replies acknowledge durable admission, never that a child finished. For long operations return an operation ID and poll or subscribe.

## Method families

| Methods | Essential arguments → response or event |
| --- | --- |
| `project.open`, `project.snapshot`, `project.watch` | Trusted host supplies canonical folder on open. Then project ID, cursor → sanitized snapshot, cursor and ordered changes. |
| `provider.list`, `route.preview` | Capability request and budget → eligibility, ranked IDs, input data quality and exclusion reasons. Preview starts nothing. |
| `plan.propose`, `plan.approve`, `task.submit`, `task.cancel` | Task graph, expected revision, actor and limits → immutable plan revision, queue state or visible conflict. Dispatch only approved tasks. |
| `agent.create`, `agent.rename`, `agent.pin`, `agent.list` | Role, project and optional provider preference → durable agent record. |
| `run.start`, `run.stop`, `run.resume`, `run.submit` | Approved task and mode, or prior run and expected revision → operation and run IDs. Interactive submit requires a human and a stopped writer. |
| `term.attach`, `term.resize`, `term.input`, `term.detach` | Run, generation, viewer ID, dimensions, input sequence → read-only or writer lease, snapshot and byte frames. Only a foreground authorized viewer may type. |
| `message.send`, `message.list`, `message.ack` | Sender from connection, target, bounded text, message ID → accepted then delivered or acknowledged status. |
| `memory.search`, `memory.propose`, `memory.decide` | Scope and query, proposed revision or accepted replacement → references and revision. Only a human can activate a rule. |
| `check.list`, `check.repeat`, `candidate.detail`, `candidate.approve`, `candidate.promote` | Candidate ID and evidence digest → current proof, eligibility or invalidation. Execute promotion through a single queue. |
| `usage.summary`, `usage.recordCharge`, `handoff.export` | Scoped interval, manual evidence or export selection → attribution coverage or preview. Human-only writes and exports. |

## Ordering and failure

Project sequence increases once per persisted event. Read snapshot and its high-water cursor consistently. Under the same serialized subscription boundary replay all newer events then tail live updates. De-duplicate by sequence. On a gap, a cursor older than retention or a slow client exceeding 256 pending control events, send `resync_required`. Rebuild the snapshot. A client tracks terminal bytes separately and requests a redraw on overflow. It never replays keystrokes after uncertain delivery.

Use typed errors with `code`, safe `message`, `retryable` and optional `currentRevision`. Include `unauthorized`, `invalid_params`, `stale_revision`, `scope_busy`, `budget_unknown`, `limit_reached`, `provider_unavailable`, `check_inconclusive`, `candidate_stale`, `key_conflict` and `resync_required`. On timeout, query operation status before retrying. Redact prompts, credentials and absolute paths in errors.

## Agent-facing subset

Use an MCP stdio server in `branchraft-mcp` that translates a narrow subset into authenticated local operations. Support initialize, capability advertisement, tools/list and tools/call following the [MCP transport specification](https://modelcontextprotocol.io/specification/latest/basic/transports). Do not expose the human wire credential or a raw request proxy.

| Tool | Capability and rules |
| --- | --- |
| `list_teammates` | Same authorized project and task group, minimal IDs and state. |
| `send_message`, `read_inbox` | Explicit team membership, current principal only, 8 KiB text limit, no shell or PTY typing. |
| `request_task` | Submit a proposed child outcome, scope and checks. It consumes no resources until approved under parent limits. |
| `search_memory`, `propose_memory` | Return allowed approved facts with IDs or stage an untrusted proposal. |
| `report_result` | Attach summary and evidence references to the caller's run. It cannot set a passing gate. |

Bind run grants to project, run generation, allowed methods and expiry. Revoke on stop. No provider can self-approve, promote, select a different actor, extract another terminal or authorize a paid call. For providers without MCP use a sanitized briefing and deliver approved messages at the next explicit task boundary.
