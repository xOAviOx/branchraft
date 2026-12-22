# BR-07 · Plan scheduling and MCP review evidence

The [orchestration packet](COORDINATED-WORK.md#br-07) was submitted on `work/br-07-orchestration`. Base `1fa1143` is the published BR-06 branch. The owner approved the [BR-06 corrections](REVIEW-BR-06.md#br-07-prerequisite-review) in `17eb228`. Leave GitHub main unchanged.

## Reproduction on 2026-12-22

The verified implementation is `ac486ab` on macOS arm64, using Apple Git 2.39.5, Rust 1.100.1, Node 24.24.0 and warm caches. Use [the walkthrough](../docs/PLANS.md) for an interactive example.

- `bash scripts/check-offline-macos.sh` passed in a fresh clone with network access denied except disposable local Unix sockets. Formatting, strict Clippy, 84 Rust tests, one doctest, TypeScript checks, 14 Node tests, fixture replay, editor build, documentation checks and two clean regenerations passed.
- The first full run at `a837d74` stopped on unsigned schema formats in the TypeScript validator. The corrected validator and both language suites now cover [valid coordination frames](../fixtures/protocol/plans.jsonl), overflowing integers, forged sender fields, cross-run reads and unknown tools. The Rust and TypeScript contracts remain v1 with negotiated capabilities.
- `npm run test:host` passed restricted and trusted fixture walkthroughs in VS Code 1.149.0. The runs captured 28 images across the existing editor scenarios. Reload restored three run records without launching duplicates. The isolated profile uses test-only in-memory credential storage for reload. Production Keychain persistence was outside this test.
- The CLI smoke run proposed and approved `shipping-v1`, dispatched cart and quote, sent a message through MCP, froze both worktrees and shut down the daemon. No real provider, external inference, package installation at runtime, integration ref or remote write was involved in that run.

## Acceptance evidence

| Case | Verified behavior |
| --- | --- |
| T07 · [Real bridge and daemon](../tests/ipc/daemon.rs) | Two real stdio sessions exchanged a message over the private daemon socket. Repeating the send yielded the same receipt and a single inbox entry. Repeating the acknowledgement yielded the same receipt and an empty inbox. A run ticket was single-use. A reader could neither request a quota pause nor read a host snapshot. Agent approval, terminal injection and another run’s inbox parameters were rejected. |
| T07 · [Run grants and tools](../crates/orchestrator/src/peer.rs) | Readers have three read methods. Revocation invalidates existing sessions. The sender cannot acknowledge the recipient’s delivery. Changed message bodies conflict on replay. Oversize and credential-like content was rejected. Proposed memory stayed outside approved search. A report could not change a run to passing. |
| T10 · [Scheduling cases](../tests/plans/coordination.rs) | Invalid DAGs, unknown checks and missing budgets fail validation. A stale approval and an unapproved dispatch fail. Pause, resume, oldest-first selection, overlapping path order, independent work, duplicate dispatch, project slots and attempt exhaustion were exercised. A two-parent task received both frozen files in a third worktree. |
| T10 · [Transactional admission](../crates/store/src/plans.rs) | An attempt consumes capacity in the same transaction as every claim, operation and event. The [Git suite](../tests/git/worktrees.rs) verifies rollback on a later busy path. The planning suite verifies a failed capacity reservation leaves one attempt and one working directory. |
| T10 · Stops and evidence | The timed test waits 21 seconds, rejects a late heartbeat and verifies the old writer remains held until preservation. A parent can request at most two direct children in scope. Cancellation stops an active child and cancels a queued one. Quota blocks the writer, pauses scheduling and preserves the report and snapshot. A real daemon crash retained an interrupted writer and blocked another dispatch. |

## Boundaries for the reviewer

The CLI drives one approved local plan and explicitly requests each dispatch. The paired editor does not expose plan controls. Fixtures have synchronous writer handles. Real provider process termination, paid usage, automatic retries, check execution, memory approval and portable handoff export are future packets. The status view preserves the local handoff. Unresolved Git merges and unverified owners must stay held. Keep the [same-user trust boundary](../SECURITY.md) in mind. The follow-up acceptance review is recorded below.

The new packages use existing locked workspace dependencies. The MCP parser enables the existing serde_json raw-value feature so a closed tool request can validate the original parameters without losing duplicate fields. The alternative is a dedicated JSON-RPC decoder. No new third-party package was added.

## BR-08 takeover review

At `80da29f`, ten coordination cases passed. Review of T07 and T10 traced the grant checks, run generation, dependency reservations, cancellation, quota stops and the two-bridge test. Inbox reads marked the page delivered before cache integrity and UTF-8 checks. The BR-08 branch now records delivery only after retrieving the whole page, rechecking the active recipient in the write transaction. An unreadable body cannot be acknowledged even by a recipient who knows its ID. All 11 coordination tests and all 13 real IPC cases passed after the correction. This is a local acceptance review.
