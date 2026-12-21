# Handoff · BR-02 ready for review

## Next session focus

Independently review [BR-02](plan/REVIEW-BR-02.md) with `git diff 17108cf...HEAD -- crates/store`. Check the recovery and replay cases against [T02 and T03](docs/TESTING.md).

## Context

- The owner requested the next implementation packet and authorized pushing `work/br-02-store` for review. Base `17108cf` is the merged [BR-01 PR](https://github.com/xOAviOx/branchraft/pull/1). The persistence role owns `crates/store`, dependency registration, private state exclusions and continuity docs. No merge or main update was requested.
- The last verified implementation commit is `2d5e9fe`. Resolve HEAD for this documentation checkpoint. No inherited edits or pending implementation changes. Check `git status --short --branch` at takeover.

## Progress

- Three [ordered migrations](crates/store/migrations/001_core.sql), a single SQLite writer, atomic request receipts and events, project snapshots, cursor replay, private artifacts, verified backup and fresh-home restore are implemented. See [integration notes](docs/STORE.md).
- `cargo test --locked --offline -p branchraft-store` passed 14 tests and one documentation example. `bash scripts/check-offline-macos.sh` passed the full foundation gate and two clean regenerations with network denied at `2d5e9fe`. [Review evidence](plan/REVIEW-BR-02.md) includes commands, counts and limitations.
- Only a fresh `Commit::Applied` start may dispatch. A crash leaves affected claims held until the trusted runtime confirms termination. Backups omit private files. Missing proof invalidates the active candidate.
- No live agent, billed service, hosted CI or production checkout is part of the tests. On the original Mac, Bash can select the pinned tools with `source ../../work/br-tools/env.sh` from the repository root. On a different machine follow [cache setup](docs/FOUNDATION.md).

## Remaining work

BR-02 stays in Review until independent review and integration. [BR-03](plan/FOUNDATION.md#br-03), the local fixture CLI and terminal runtime, is the next ready implementation packet. Start it from current upstream main after checking the [board](plan/BOARD.md). If this branch is still pending, preserve its checkpoint and reconcile board changes at integration. BR-04 will connect both modules. No other writer is known to be active.
