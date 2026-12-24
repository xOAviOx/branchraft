# Acceptance and local verification

The IDs below are stable test obligations. All checks start from synthetic fixtures and dedicated temporary directories. Record pass, fail, skipped or blocked with the command and environment. Only actual executions can pass. See [BR-01 evidence](../plan/REVIEW-BR-01.md) for the T01 result and protocol coverage of T02. [BR-02 evidence](../plan/REVIEW-BR-02.md) covers the storage portion of T02 and the T03 recovery cases.

Run `cargo test --locked --offline -p branchraft-git --test worktrees` for T06 and the T15 preservation cases. See the [BR-06 evidence](../plan/REVIEW-BR-06.md) for the distinction between journal restart tests and full process fault injection.

For T07 and T10 run the [coordination tests](../tests/plans/coordination.rs) and [real daemon cases](../tests/ipc/daemon.rs). The [BR-07 evidence](../plan/REVIEW-BR-07.md) records the scope and remaining limits.

For T05 and the ingestion portion of T11, run `cargo test --locked --offline -p branchraft-providers --test adapters` and follow the [BR-08 evidence](../plan/REVIEW-BR-08.md). The [offline demo](PROVIDERS.md) shows a cumulative session across attempts.

For T11 run `cargo test --locked --offline -p branchraft-policy --test routing --test ledger`, `cargo test --locked --offline -p branchraft-orchestrator --test coordination routing::`, `cargo test --locked --offline -p branchraft-store durable_routing` and `cargo test --locked --offline -p branchraft-cli --test ipc paired_owner`. The [cost walkthrough](ROUTING-GUIDE.md) prints the two policies and totals before and after late evidence. See [BR-10 results](../plan/REVIEW-BR-10.md).

For T12 and T18 use `cargo test --locked --offline -p branchraft-orchestrator --test coordination memory::`, `cargo test --locked --offline -p branchraft-cli --test ipc paired_memory` and the [BR-09 acceptance evidence](../plan/REVIEW-BR-09.md).

For BR-11 through BR-15 see the [delivery walkthrough](DELIVERY-GUIDE.md), [probe tests](../crates/checks/tests/shipping.rs), [promotion tests](../tests/promotion/flow.rs), [crash boundary tests](../crates/orchestrator/src/delivery_tests.rs), [editor journey](../tests/journey/shipping.mjs) and [package guide](RELEASE.md). Run the installer rehearsal separately from a graphical walkthrough.

## Test matrix

| ID | Exercise | Required observation |
| --- | --- | --- |
| T01 | Clean checkout, toolchain pins, schema generation, fake CLI launched with no provider binaries or keys. | Build from warm cache succeeds with network disabled. Fixture outputs the same deterministic records. |
| T02 | Two clients submit the same key, lose the reply, reconnect on a stale cursor and send a stale revision. | One mutation and one durable event. Stale changes refused, watch resync has no gap, incompatible protocol fails clearly. |
| T03 | Migrate a previous DB, interrupt an operation and restore a verified backup in a new home. | No duplicate job, no lost accepted decision, no new admission while uncertain writes exist. |
| T04 | Launch two PTYs, send Unicode, resize, change foreground lease, detach and reattach after editor restart. | Input reaches only the correct run. No duplicate tabs, orphaned writer or replayed input. Memory remains bounded under a slow viewer. |
| T05 | Replay synthetic Codex and Claude streams with splits, malformed data, permission hold, nonzero exit, usage limit and interrupted completion. | Correct states, no approval bypass, no inference, no pass from missing evidence. |
| T06 | Race same-path, ancestor/child and disjoint path claims. Include staged, untracked, ignored, committed, rename, case alias and symlink attempts. | Exactly one contested writer, independent task proceeds, off-scope work held, source checkout unchanged. |
| T07 | Duplicate directed message, revoked identity, unauthorized peer read, proposed child exceeding scope, and lost acknowledgement. | Replay deduplicated, restricted actions denied, no terminal injection, delivery and acknowledgement distinct. |
| T08 | Navigate compact and comfortable panels with keyboard, theme changes and 180/240/360 px widths. | Stable selection, readable labels and focus, actionable empty/error states, secondary details on demand. Capture screenshots. |
| T09 | Real editor host with fixture binaries, stale page message, reload, pin, rename, filter, stop, resume and restricted workspace. | Native editor tab works. No process in restricted mode. Stale UI action rejected. Closing a tab detaches. |
| T10 | Cyclic plans, dependencies, partial reservation, suspect worker, quota stop and cancelled parent. | No deadlock, no half reservation, old run fenced, bounded children, preserved work and visible handoff. |
| T11 | Fixture class ratings and prices from [routing](ROUTING.md), unknown-price provider, repeated events, cumulative session usage, manual reconciled charge. | Correct route and reasons, no duplicate tokens or debits, unknown displayed and excluded from actual totals. |
| T12 | Accept, supersede and export a rule across two provider adapters. Repeat from a different project. | Same approved revisions in both permitted briefings, stale candidate invalidated. No raw secrets or cross-project results. |
| T13 | Execute all five [shipping scenarios](COUNTEREXAMPLE.md), including equal but wrong, plus invalid observer and non-reproducible responses. | 42 valid inputs, 11 initial mismatches, first witness (10000,1). Approved final behavior passes 84 individual policy checks. Bad observation is inconclusive. |
| T14 | A and B pass independently. Their combined tree fails. Then repair. Race with a changed integration head or changed policy after approval. | Held with reproducible evidence. Old proof cannot move the target. Only retested C reaches the owned ref. No source branch or remote update. |
| T15 | Kill daemon before and after ref update, retry identical operation, fill disk and simulate dirty abandoned worktree. | Journal resolves once, unknown work preserved, unknown state holds promotion. |
| T16 | Untrusted workspace, path traversal, malformed wire payloads, HTML/control characters, unauthorized approval and leaked-looking fixture values. | Fail closed. No shell injection, privilege expansion, credential in logs or unauthorized execution. |
| T17 | Full offline demo, packaging, install with clean profile, rollback, global pause and low-risk auto-promotion positive and negative cases. | Zero network calls required. Confirmed manual path works with automation disabled. High-risk changes and missing proof never auto-promote. |
| T18 | Hand a partially completed task to a different assistant using the packet, repository state and no original chat. | It finds task ID, changes, pending evidence and next command. No duplicate work or inferred approval. |

See the [BR-03 review evidence](../plan/REVIEW-BR-03.md) for T04 in a local process harness and the synthetic portion of T05.

For the [BR-04 cross-process checks](../plan/REVIEW-BR-04.md) run `cargo test --locked --offline -p branchraft-cli --test ipc`. This suite builds the fixture and daemon locally, uses private disposable sockets and exercises T02, T03, T04 and the socket part of T16. The [CLI walkthrough](DAEMON.md) exercises both run modes. Use `bash scripts/check-offline-macos.sh` on a clean committed tree for OS network denial, with a scoped Unix socket exception under the disposable test root.

## Local command contract

Future root scripts must fail on a failed required subcheck. From the workspace root run `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked --offline -- -D warnings`, `cargo test --workspace --locked --offline`, `npm run typecheck`, `npm test`, `npm run test:host` and `npm run check:docs`. `npm run check:local` aggregates them once all are implemented. Use local binaries and isolated extension profiles. Package validation is separate.

Run a focused case first, then the relevant suite. If a test is flaky, repeat with its seed and one isolated execution. Store the shortest reproduction. A manual screenshot cannot substitute for the API-level host test. Fakes prove parsing and control flow only. Live smoke tests, if separately authorized, record exact provider versions and limitations without publishing transcripts.

## Performance and release evidence

Measure idle daemon RSS, active terminal memory, cold and warm attach, input echo under load, slow-consumer behavior, queue wait and recovery time for 1, 2 and 8 fixtures. Report machine, profile, samples and provider memory separately. Start with targets of under 100 ms p95 local input echo and under two seconds to a warm fixture terminal. Establish a measured baseline before adding performance gates. No borrowed upstream benchmark claims.

For each release attach a redacted matrix of passed and missing cases, build commit, supported platform and tool versions, bundle checksum, offline result and known limitations. Block release if a safety invariant, required gate or supported operating path has no evidence.
