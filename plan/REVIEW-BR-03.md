# BR-03 · Review evidence

**Status** — Author checks passed. Independent review and integration remain pending. Branch `work/br-03-runtime` starts at `17108cf`, the merged BR-01 tree. The runtime is independent of [BR-02](https://github.com/xOAviOx/branchraft/tree/work/br-02-store).

## What changed

The [fixture CLI](../fixtures/cli/src/main.rs) runs as a real local child. The [provider adapter](../crates/providers/src/fixture/mod.rs) owns the synthetic formats. The [runtime](../crates/runtime/src/lib.rs) owns sessions, viewers, input, process groups and exit accounting. Review [the integration guide](../docs/RUNTIME-GUIDE.md) for exact limits and deferred work.

## Evidence

Verified implementation `7418903` after fixture scaffold `b25cc85`, runtime core `fe18af7` and process tests `14c4173`. Tested on macOS arm64 with Rust and Cargo 1.100.1, Node 24.24.0, npm 11.21.3 and Apple Git 2.39.5 in the pinned build shell. No hosted runner or live model participated.

| Check | Result |
| --- | --- |
| `cargo test --locked --offline -p branchraft-runtime -p branchraft-providers -p branchraft-fixture-cli` | Passed 13 tests, including eight real process cases and five unit cases. |
| `cargo test --locked --offline -p branchraft-fixture-cli --test runtime` | All eight process tests passed three consecutive runs. |
| `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | Passed. |
| `cargo test --workspace --locked --offline` | 22 tests passed across domain, wire, runtime, providers and the fixture harness. |
| `npm run check:foundation` | Passed, including strict TypeScript, 9 Node tests, documentation checks, generated contract and fixture replay. |
| `bash scripts/check-offline-macos.sh` | Passed on a clean local clone with network denied. Warm caches sufficed. Both protocol regeneration passes left the tree clean. |

## Acceptance scope

**T04 runtime harness** passed. The [integration tests](../fixtures/cli/tests/runtime.rs) use two PTYs, assert initial and changed kernel sizes, exchange Unicode, enter and leave the alternate screen and rotate foreground access. Duplicate launches, stale input, prior generations, cross-session grants and invalid sizes are refused. Dropping viewers and reattaching simulates client restart. A stalled viewer falls behind a 6,000-line burst, receives a partial redraw and cannot stall another terminal. Split clipboard commands are filtered and old device queries do not replay. One test waits through the full interrupt grace period and confirms the same-group descendant disappears while the draft file survives.

**T05 fixture portion** passed. The child emits hand-authored [Codex-shaped](../fixtures/cli/codex.jsonl) and [Claude-shaped](../fixtures/cli/claude.jsonl) events, plus generic split, malformed, oversized, truncated, missing, permission, quota, scope, error, nonzero, stderr and interruption scenarios. No missing or interrupted result yields reported success. Duplicate usage IDs count once and mismatches invalidate the stream. The fixture provides no approval or automatic continuation mechanism.

The initial process harness exposed a Darwin permission error when signaling a group with only an exited leader. The fix separates reaping from confirmation of group disappearance. Final tests exercise both timely exits and forced shutdown. There is no claim of complete terminal emulation, editor restart across a real socket, malicious process containment, live CLI compatibility or daemon-crash recovery.

## Integration with the store

A disposable compatibility check combined the runtime sources at `7418903` and `crates/store` from `916fdcb`. The combined workspace passed Clippy and 36 Rust tests plus one documentation example with network denied. That exercise did not connect the APIs or merge either branch.

During integration, retain all workspace members, rusqlite with bundled SQLite and backup, sha2, and the runtime dependencies. Share one rustix entry with `fs`, `process` and `termios` features. Retain a single thiserror and tempfile entry. Resolve Cargo.lock from the combined manifest offline and inspect the diff. Reconcile both reviews in the board, README, handoff and context. Run the full clean offline gate on the actual integration commit. Start BR-04 only after both prerequisites have been reviewed and integrated.
