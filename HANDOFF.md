# Handoff · BR-10 routing ready for review

## Next session focus

Review [BR-10 evidence](plan/REVIEW-BR-10.md) against T11. Start with `cargo run --locked --offline -p branchraft-policy --example cost_replay`. Expect Balanced to select B, Quality to select A and one accepted task to cost 600 synthetic USD micros after late evidence.

## Context

The owner requested review and push of BR-09, then [BR-10](plan/COORDINATED-WORK.md#br-10) on its own branch. The reviewed `work/br-09-memory` tip `fc76756` was pushed and verified. It redacts spaced credentials and path delimiters and requires review of affected legacy facts. See the [review](plan/REVIEW-BR-09.md#br-10-takeover-review).

Routing owns `work/br-10-routing` from `fc76756`. The last tested implementation is `edb1500`. Resolve the documentation tip with `git rev-parse HEAD`. Keep GitHub main at `17108cf` and local main at `2e6dfb2`. No inherited edits, other writers or pending implementation work. On the original Mac, Bash can load the pinned tools with `source ../../work/br-tools/env.sh`.

## Progress

- [Routing](crates/policy/src/routing/mod.rs) uses eligibility before scoring. [Accounting](crates/store/src/accounting.rs) binds each choice to the path reservation and reads measured usage separately from invoices. [Migration 011](crates/store/migrations/011_routing.sql) keeps historical prices, finishes and manual corrections.
- [Decision D16](docs/DECISIONS.md) and the [walkthrough](docs/ROUTING-GUIDE.md) cover the paired CLI. Provider data is synthetic. A capped pin cannot bypass eligibility. Quota pauses the plan. Only an owner can resume or supply a bill.
- `bash scripts/check-offline-macos.sh` passed in a fresh network-denied clone with 124 Rust tests, one doctest, 14 Node tests and two clean regenerations. `npm run test:host` passed in disposable restricted and trusted VS Code profiles with 28 captures.
- Validation found a restart lock held through a duplicate descriptor and a history window ordered by assignment time. Both have regression tests. The CLI walkthrough and TypeScript round trip passed for all 18 responses.

## Limits and next packet

The CLI does not launch providers, accept a frozen tree or retry after quota. Accepted repairs and reviewer contributions are replay data. Editor routing controls wait for BR-13. Production Keychain persistence and live AI were outside these checks. The next ready implementation packet is [BR-11](plan/DELIVERY.md#br-11) for trusted checks and manually approved local promotion. Never treat a passing fixture, billing evidence or a writer’s report as approval.
