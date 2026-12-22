# Handoff · BR-07 ready for review

## Next session focus

Review [BR-07](plan/REVIEW-BR-07.md) against T07 and T10. Start with `cargo test --offline --locked -p branchraft-orchestrator --test coordination` and trace the real message exchange in [the daemon tests](tests/ipc/daemon.rs).

## Context

The owner requested BR-06 review, explicitly approved its fixes and requested BR-07 on a feature branch. The base is `1fa1143` on `work/br-06-worktrees`. Orchestration owns `work/br-07-orchestration`. The implementation verified at `ac486ab` is followed by documentation and review evidence. Resolve the current tip with `git log -5 --oneline`. Local main was `2e6dfb2` and GitHub main was `17108cf` at takeover. Keep both unchanged.

## Progress

- `17eb228` fixed three [BR-06 findings](plan/REVIEW-BR-06.md#br-07-prerequisite-review) covering hidden source edits, nested roots and safe replay.
- `3a05714` journaled plans, child requests, stop evidence and inbox delivery. `aca1525` connected the CLI, daemon, orchestrator and MCP bridge. `a837d74` added verified dependency bases and real regression tests.
- The first full run caught a TypeScript schema compatibility issue. `ac486ab` corrected it and added shared valid and invalid frames. The clean offline build passed 84 Rust tests, one doctest, 14 Node tests and two protocol regenerations. Both editor walks passed with the existing test-only credential harness. See [evidence](plan/REVIEW-BR-07.md).
- No unrelated or pending implementation edits at the documentation checkpoint. The [board](plan/BOARD.md) records review status. BR-08 is the next ready implementation packet. BR-09 waits for BR-07 review.

## Decisions and limits

Read the [planning guide](docs/PLANS.md) and [D13](docs/DECISIONS.md). Use a new private CLI home for the synthetic project. Migration 008 and two guarded v1 methods preserve the existing editor path. Only the authenticated human can approve a plan or child. A missed heartbeat, quota or cancellation fences the writer. A freeze preserves work without granting approval.

The bridge supports local fixtures only. No real providers, paid calls, automatic repair, check execution or promotion. Keep any interrupted workspace and its journal intact. Independent BR-07 review is open. On the original Mac, use `source ../../work/br-tools/env.sh` in Bash. Elsewhere follow [setup](docs/FOUNDATION.md).
