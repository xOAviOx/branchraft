# BR-02 · Review evidence

**Status** — Author checks passed. Independent review and integration are pending. Branch `work/br-02-store` starts at the BR-01 merge `17108cf`. Implementation commits are `95f71a5`, `affb404`, `612e7e3` and `2d5e9fe`.

## What changed

The [store](../docs/STORE.md) owns a single SQLite connection, ordered migrations, a private writer lock, project-scoped constraints, optimistic task changes, approved decision history, start intents, recovery, event replay and cache retention. Other packets can use [the temporary fixture](../crates/store/src/fixture.rs) with a fresh path. Database calls never launch Git or an agent.

## Evidence

Tested `2d5e9fe` on macOS arm64 with Rust and Cargo 1.100.1, Node 24.24.0, npm 11.21.3 and Apple Git 2.39.5 inside the pinned build shell. The [test cases](../crates/store/src/tests.rs) use disposable directories and fixed synthetic IDs. The crash scenario launches a copy of the Rust test executable with an empty inherited environment.

| Check | Result |
| --- | --- |
| `cargo test --locked --offline -p branchraft-store` | 14 tests and one documentation example passed. |
| `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | Passed. |
| `cargo test --workspace --locked --offline` | 23 tests passed across domain, wire and store, plus the fixture documentation example. |
| `npm run check:foundation` | Passed. Includes the Rust checks, documentation graph, TypeScript, 9 Node tests, protocol drift and fixture replay. |
| `bash scripts/check-offline-macos.sh` | Passed. A disposable clone built from warmed caches with network access denied. Both protocol regenerations left a clean tree. |

No real provider, hosted runner or paid API was used.

## Acceptance boundaries

- **T02 storage** passed. Two threads sharing one key receive one original receipt and one replay. Only one start can dispatch. Tests cover a lost reply across reopen, changed input, stale revisions, failed writes after event insertion, scoping, event gaps and replay after an expired cursor. Protocol negotiation remains covered by BR-01. Live reconnect and watch over authenticated sockets await BR-04.
- **T03** passed. A previous database holds an approved decision. A child upgrades it, commits a start and exits with status 73 before completion or cleanup. Reopen interrupts the job and keeps its claim. A verified backup restored into a new home retains one job and the decision. A repeated start replays its receipt. A different start is blocked until a runtime confirmation matches the interrupted generation. Repeating confirmation has no second effect.
- **Negative cases** passed. The suite injects invalid SQL after a schema change and restores the pre-upgrade backup. It checks newer versions, checksum drift, corrupt input, private permissions, second-writer exclusion, exact scope contention, cache substitution, budget limits and missing proof. Missing cache bodies no longer consume the restored quota. Budget tests simulate full usage through fixture metadata.
- **Open boundaries** include checking real process termination, path aliases and ancestor conflicts, worktree ownership, Git promotion recovery, live subscriptions and provider behavior. Backup files omit private artifact bodies. No full-disk or power-loss claim is made.

## Independent review

Compare `git diff 17108cf...HEAD -- crates/store` with [BR-02](FOUNDATION.md#br-02) and the [data contract](../docs/DATA.md). Check the post-commit dispatch condition, recovery of acknowledged starts, scope of actor keys and handling of missing proof. Reproduce the isolated build before integration. Once reviewed and merged, mark BR-02 Done and BR-06 Ready. BR-03 is already independent. BR-04 still needs both BR-02 and BR-03.
