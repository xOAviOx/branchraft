# Handoff · BR-06 ready for review

## Next session focus

Review [BR-06](plan/REVIEW-BR-06.md) against [T06 and preservation in T15](docs/TESTING.md). Start with `cargo test --locked --offline -p branchraft-git --test worktrees` and trace the recovery tests through [snapshot reconciliation](crates/git/src/snapshot.rs).

## Context

- The owner asked to preserve the other contributor’s work, continue on a feature branch and leave GitHub main unchanged. The inherited editor commit `2e6dfb2` was already published at `work/br-05-editor`. The previous contributor had advanced local main to it. GitHub main was `17108cf` at takeover.
- Git integration owns `work/br-06-worktrees`. Last verified implementation `7e5b531` includes the [scope parser](crates/domain/src/scope.rs), [store journal](crates/store/src/trees.rs), [Git library](crates/git/src/lib.rs) and [disposable repositories](tests/git/factory.rs). The follow-up commit contains documentation and evidence. Resolve the latest commit with `git log -5 --oneline` and check `git status --short --branch`.
- No pending inherited changes or other active writer observed. Work on the next dependent packet, BR-07, waits for review of BR-06. See [board](plan/BOARD.md).

## Progress

`bash scripts/check-offline-macos.sh` passed on the inherited branch and the BR-06 implementation. BR-06 passed 68 Rust tests, one doctest, 14 Node tests and two clean regenerations. `npm run test:host` passed both editor walkthroughs on each version. The reload test uses a test-only in-memory credential. See the [evidence and limitations](plan/REVIEW-BR-06.md). On the original Mac, load the pinned tools in Bash with `source ../../work/br-tools/env.sh`. Elsewhere follow [setup](docs/FOUNDATION.md).

## Decisions and limits

[Decision D12](docs/DECISIONS.md) and [migration 007](crates/store/migrations/007_worktree_ownership.sql) keep claims until publication of a verified private snapshot. A failed or interrupted writer stays owned. Preserve its files and its journal. Never treat a frozen candidate as an approved change. Read the [worktree guide](docs/WORKTREES.md) before changing the boundaries.

The feature is exercised against synchronous local fixtures only. The editor has no Git dispatch command. No promotion, live providers, paid calls or automated cleanup. Independent review remains open.
