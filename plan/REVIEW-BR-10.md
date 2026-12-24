# BR-10 · Routing and accounting evidence

The [BR-10 packet](COORDINATED-WORK.md#br-10) is ready for review on `work/br-10-routing`. The base is `fc76756`, the published [BR-09 review fix](REVIEW-BR-09.md#br-10-takeover-review). The tested implementation is `edb1500`. Both main refs remain outside the change.

## Reproduce on macOS

Use the [pinned setup](../docs/FOUNDATION.md) with warm caches. The [walkthrough](../docs/ROUTING-GUIDE.md) has a standalone accounting replay and a paired CLI exercise. The test environment on 2026-12-23 was macOS arm64, Apple Git 2.39.5, Rust 1.100.1 and Node 24.24.0.

- `bash scripts/check-offline-macos.sh` passed on a clean clone with network access denied except disposable Unix sockets. Formatting, strict Clippy, 124 Rust tests, one doctest, TypeScript checks, 14 Node tests, documentation checks, fixture replay, the editor build and two clean schema regenerations passed.
- `npm run test:host` passed in restricted and trusted VS Code 1.149.0 profiles with 28 captures across three themes, three widths and two densities. It checked navigation, reload, detach, explicit stop and reconnection. The trusted walkthrough used in-memory test credentials. Production Keychain persistence was outside the run.
- The documented CLI commands ran in a disposable home. The TypeScript decoder read and re-encoded all 18 actual Rust responses byte for byte, including four route receipts or previews and three cost reports. Replaying the accounting example reproduced identical JSON. No external process for AI, account, billing API, new library or paid service was needed.

## T11 results

| Scenario | Observation |
| --- | --- |
| [Eligibility and rank](../tests/routing/score.rs) | Balanced selected B at 0.765 over A at 0.665. Quality selected A at 0.825 over B at 0.7425. Economy selected B. Capability, trust, context, quota, capacity, unknown rate and missing bound cases exercised exclusions. A pin can change the winner only among eligible profiles. |
| [Atomic admission](../tests/routing/flow.rs) | A hard cap held the unknown-price U pin. The other task ran. A second dispatch consumed no attempt until an eligible override was saved. A retried key used one claim and decision. Quota paused dispatch. After owner resume the next task used a different profile. Neither frozen tree counted as accepted. |
| [Durability and scope](../crates/store/src/tests.rs) | A duplicated measurement produced one record. After restart the chosen card estimated 90 USD micros including cache and reasoning subsets. The sourced line was 45. Agent writes failed, another project saw neither report details nor the receipt, and a pre-routing snapshot remained unpriced. |
| [Billing and productivity](../tests/routing/ledger.rs) | The partial run cost 500. The missing repair bill kept the actual total unknown. Later delivery of 100 established one accepted task costing 600. The independent abandonment added 80 to overall spend. A separate reviewer case counted 100 more without a second acceptance. Mixed currencies and absent evidence suppressed aggregate actuals. |
| [Paired transport](../tests/ipc/daemon.rs) | Two held tasks consumed zero attempts. Updating the policy allowed one dispatch. The stored receipt matched the preview. Duplicate billing references counted once. In the walkthrough the total changed from unknown to 42 to 37 after an audited correction. [Protocol examples](../fixtures/protocol/routing.jsonl) and [rejections](../fixtures/protocol/rejected.txt) cover owner-only actions. |

## Issues found during validation

The first clean run at `f6547b6` hit a writer lock on immediate restart of the BR-09 handoff. A [regression](../crates/store/src/database.rs) reproduced this when a duplicate file descriptor was still open. Shutdown now releases the writer lock explicitly after SQLite closes. A second live writer is still rejected. The original restart scenario and isolated build passed at `719f7e8`.

A separate test showed that overlapping tasks could enter history in start order. The corrected history selects recent completed tasks in finish order. It uses start time as a lower bound when a historical duration is unavailable.

## Boundaries

[Decision D16](../docs/DECISIONS.md) covers [migration 011](../crates/store/migrations/011_routing.sql) and the paired v1 commands. The plan has at most 64 attempts. The local report stops at 512 distinct invoice records and never silently truncates. Queue and elapsed seconds use persisted fixture timestamps. Backward clock differences produce unknown durations. Routing decisions count explicit policy saves consumed by an assignment. Account-only spend stays separate. Billing references are owner assertions and must be opaque.

All [profiles](../fixtures/cost/profiles.json) and prices are illustrative. No real provider ranking, credential discovery, billing import or quota reset is implied. A plan worktree has no automatic provider token stream. BR-08 standalone fixture measurements remain available via `run.usage`. Acceptance, repairs and support reviews in the [accounting replay](../crates/policy/examples/cost_replay.rs) are supplied observations. The daemon cannot promote work or accept a run from an agent report. BR-11 owns verification, BR-13 integrates the editor and BR-14 owns controlled retries.

## BR-11 takeover review

Reviewed `341af12` against T11. The four ledger, five scoring, one store restart, three scheduler and one authenticated CLI case passed offline. The cost replay matched the earlier artifact byte for byte. Confirmed that eligibility is checked at reservation, duplicate receipts are idempotent, ambiguous costs remain unknown, and a frozen run earns no acceptance credit. No blocking finding for fixture delivery. The private branch already points at the reviewed commit.
