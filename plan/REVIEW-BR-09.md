# BR-09 · Memory and handoff evidence

The [memory packet](COORDINATED-WORK.md#br-09) is ready for acceptance review on `work/br-09-memory`. Its base is `cf37a76`, the published [BR-08 review correction](REVIEW-BR-08.md#br-09-takeover-review). The tested implementation is `63c3ded`. Neither main branch is part of this update.

## Reproduction on 2026-12-22

Use macOS arm64, Apple Git 2.39.5, Rust 1.100.1, Node 24.24.0 and [warm caches](../docs/FOUNDATION.md). The [shipping walkthrough](../docs/MEMORY-GUIDE.md) includes the complete CLI scenario.

- `bash scripts/check-offline-macos.sh` passed in a fresh clone with networking denied except disposable Unix sockets. Formatting, strict Clippy, 107 Rust tests, one doctest, TypeScript checks, 14 Node tests, documentation checks, editor build, deterministic fixture replay and two clean schema regenerations passed.
- `npm run test:host` passed with disposable restricted and trusted VS Code 1.149.0 profiles and captured 28 images across three themes, both densities and three widths. It checked navigation, reload, detach, explicit stop and reconnection without duplicate launches. Reload used in-memory test credentials. Production Keychain persistence was outside this run.
- A separate CLI run approved the bundled rule, read the cart briefing, acknowledged it through the real stdio bridge, simulated quota exhaustion and froze the attempt. The local packet identified `cart-unit` as pending. The inventory returned one retained snapshot and one worktree. No replacement ran.

## Evidence by scenario

| Scenario | Observed result |
| --- | --- |
| T12 · [Identity and review](../tests/memory/flow.rs) | A proposed note stayed out of search. Human acceptance exposed it to the assigned task only. A second project with the same task and run names received no rule. The paired CLI and MCP test denies agent decisions and a reader cannot acknowledge on a writer’s behalf. |
| T12 · [Provider parity](../tests/memory/flow.rs) | The Codex and Claude executable shims consumed their own scoped JSON briefings over stdin and received the same approved rule and revision. Page digests differed by attempt. Substituting the other run’s digest failed. A proposal alone did not change the approved inputs. Explicit supersession invalidated the old digest and gated results until the new page was acknowledged. |
| T12 · [Dependency invalidation](../crates/store/src/tests.rs) | A fixture candidate in checking became stale when its input changed. An unrelated candidate stayed in checking. Historical revisions remained linked and an attempt to approve stale evidence failed. Forgetting a stale head failed. Forgetting the latest head cleared the stored text and search results. |
| T12 · [Bounds](../crates/policy/tests/briefing.rs) | A 25-rule briefing survived reversed input order and multiple pages within the 12 KiB limit. The [coordination tests](../tests/memory/flow.rs) require all pages before reporting. Expiry withdrew a rule and made the writer heartbeat require a fresh acknowledgement. |
| T18 · [Fresh reviewer](../tests/memory/flow.rs) | The fixture stopped on quota after editing the cart. A new coordinator opened the local database, inspected the frozen commit and rendered a packet with a task ID, changed path, evidence ID, pending check and next command. A later edit, patch contents and a private absolute path did not appear. Scheduling remained paused with one attempt. |
| T18 · [Real transport](../tests/ipc/daemon.rs) | The authenticated CLI, daemon and MCP bridge agreed on the same page. A writer submitted evidence and stopped on quota. A local Markdown preview redacted the report. A read-only inventory left the approved rule intact. [Shared protocol frames](../fixtures/protocol/memory.jsonl) pass the Rust and TypeScript codecs. |

## Limits for the reviewer

An early storage check exposed a schema 1 snapshot querying a column introduced in schema 10. The original backup and restore test now passes. A separate schema 9 migration test verifies one initial briefing across two opens of the memory index. Older untyped decisions remain outside the reviewed index.

The fixture supports explicit rule changes and expiry. Automatic detection of deleted source symbols, execution of checks, linked replacement writers and editor memory controls are outside this packet. Acknowledgement verifies the exact digest presented by the writer. It cannot prove comprehension. A frozen run with stale context cannot supply a fresh proof. BR-11 must bind new checks to the current inputs. Redaction is heuristic. Inspect every preview locally. Forgetting cannot recall earlier copies or erase existing backups.

[Decision D15](../docs/DECISIONS.md) records the policy boundary. The new local policy crate reuses the workspace domain, `serde_json` for bounded encoding and `sha2` for page identity. The CLI also uses `serde_json` for typed stdin. Both libraries are locked and available under MIT or Apache-2.0. An explicit page-version table and a command per draft field were alternatives. The provider and runtime test dependencies are existing local crates. No external package or service was added.

## BR-10 takeover review

At `bd17c03` all five T12 and T18 integration cases passed, including expiry, frozen snapshots and restart. Review found a gap in handoff redaction for credentials with spaces around separators and absolute paths after punctuation. A regression reproduced it. The revised filter covers those forms and keeps common names such as `task-42` visible. Older matching approvals retain a redacted reference that blocks acknowledgement until owner review. Opening the coordinator refreshes affected digests. Five policy tests, 20 store tests, a doctest, five memory workflow cases and strict Clippy passed after the correction. Redaction remains heuristic and local inspection is still required.
