# Handoff · BR-04 ready for review

## Next session focus

Independently review `work/br-04-daemon` against the [BR-04 acceptance record](plan/REVIEW-BR-04.md). Start with `git log -5 --oneline`, then reproduce `bash scripts/check-offline-macos.sh` on a clean checkout.

## Context

- The owner requested BR-02 and BR-03 integration, [BR-04](plan/FOUNDATION.md#br-04) implementation and an offline-checked feature branch push. Base `17108cf`. Merge `3304a53` retains `38dd005` and `916fdcb`. Main and the two original branches remain separate.
- The integrator owns this checkpoint. Last verified implementation `fc26d3b`. Resolve the latest documentation commit with `git rev-parse HEAD`. The [board](plan/BOARD.md) records BR-04 in Review. Independent review and main integration are pending.

## Progress

The [daemon and CLI](docs/DAEMON.md) connect the SQLite journal and PTY runtime. The [cross-process tests](tests/ipc/daemon.rs) exercise election, admission, replay, watch overflow, viewer ownership, terminal restoration, daemon loss, lock replacement and socket rejection. The [editor examples](fixtures/protocol/daemon.jsonl) contain 33 sanitized v1 frames.

`npm run check:foundation` and `bash scripts/check-offline-macos.sh` passed for the implementation with 48 Rust tests, one doctest, nine Node tests and two clean regeneration passes in the isolated run. The CLI walkthrough also passed with two attachments and one managed run from two identical requests. The remaining changes after `fc26d3b` are documentation, board and handoff updates. No inherited edits or known unfinished code changes.

## Decisions and limits

Follow [D11](docs/DECISIONS.md) and [security guidance](SECURITY.md). The fixture home holds a local pairing file. The editor will need OS-backed credential storage and Workspace Trust. Migration 004 separates clean exit from verification. Migration 005 persists writer identity before dispatch. If an armed lock is unavailable or has changed, preserve the entire home and keep the project blocked. Never infer termination from a PID or replay terminal input.

Use the [pinned tools](docs/FOUNDATION.md). On the original Mac, run `source ../../work/br-tools/env.sh` from Bash at repository root. Build and test without live providers. The [BR-05 editor](plan/FOUNDATION.md#br-05) remains gated on BR-04 review. No pull request, main update or further push is implied.
