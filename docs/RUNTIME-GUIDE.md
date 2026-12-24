# BR-03 runtime guide

The [runtime](../crates/runtime/src/lib.rs) owns the child processes. The [fixture adapter](../crates/providers/src/fixture/mod.rs) selects fixed arguments and translates synthetic records. The [fixture executable](../fixtures/cli/src/main.rs) exercises both sides of the [runtime contract](RUNTIME.md). Only the local fixture has been enabled. See the [BR-04 daemon](DAEMON.md) for the guarded fixture profile and CLI.

## Reproduce locally

Use the [pinned tools and warm caches](FOUNDATION.md). Refresh the Cargo cache with `cargo fetch --locked` when first switching to this lockfile. From the repository root on macOS, run these checks.

~~~sh
cargo test --locked --offline -p branchraft-runtime -p branchraft-providers -p branchraft-fixture-cli
cargo test --locked --offline -p branchraft-fixture-cli --test runtime independent_terminals
cargo test --locked --offline -p branchraft-fixture-cli --test runtime managed_evidence
npm run check:foundation
~~~

The [integration harness](../fixtures/cli/tests/runtime.rs) resolves the binary built by Cargo, creates temporary directories and uses real PTYs and pipes. One test deliberately waits through a five-second interrupt grace period. The workspace check includes the runtime suite. For network denial and two clean schema regenerations, run `bash scripts/check-offline-macos.sh` on a clean committed tree.

To see the fake program's raw split-stream output in isolation, use an empty environment.

~~~sh
cargo build --locked --offline -p branchraft-fixture-cli
env -i HOME=/var/empty target/debug/branchraft-fixture-cli job split
~~~

This last command prints only the fixture stream. Exercise the supervisor through the tests above. The original `npm run fixture` still demonstrates the in-memory BR-01 protocol.

## BR-04 integration

- Keep one `Runtime` in the daemon. After workspace trust, resolve the approved fixture executable outside the checkout being worked on. Supply the canonical path and an owned scratch directory. Never deserialize executable paths, arguments or adapter choices directly into a launch. The fixture probe checks local installation metadata. It does not authenticate a binary or establish OS isolation.
- Dispatch exactly once from a fresh, authorized durable intent. Supply the project ID, run ID and attempt generation as `Key`. Keep this key beside every callback. Reject stale generations before routing viewer requests. A duplicate run in the registry is busy, including during exit accounting. Each project has two managed slots. The registry has four slots total. Exited sessions count until retirement.
- For interactive mode set `Size` before spawn. A session survives all viewer drops. Reopening a tab should call `attach` on the same session. Keep one viewer per authorized terminal and poll for frames. Only call `foreground` on an authorized focus change. This revokes the previous writer. Blur or drop the old viewer on loss of focus. Viewers are in-process handles and need authentication and ownership checks at the socket boundary.
- Start input sequences at one on each new lease. A nonblocking write returns the accepted byte count. Only a known unaccepted suffix may be sent with the next sequence. Backpressure accepts zero bytes. Never retry input after an ambiguous delivery. Only the current lease can resize the PTY. Send no automated responses to permission prompts.
- The initial frame and any frame after a retention gap ask the client to redraw. Use the plain screen, cursor and alternate-screen flag as a partial reconstruction. The terminal host owns layout, UTF-8 framing and redraw. Device status and attribute queries are delivered only to the live writer for the same lease. They are absent from snapshots. A read-only viewer may see sequence numbers skip those private frames.
- Managed mode accepts an optional one-shot stdin payload up to 64 KiB from a trusted adapter. See the [BR-08 examples](PROVIDERS.md). It has no interactive input. Read normalized events and de-duplicated usage. Wait for the exit report. `Reported` requires one complete positive terminal record, exit zero, closed group, successful drain and no cancellation. It is provider evidence only. The orchestrator must independently verify changes. A PTY can return `InteractiveExit`, never `Reported`.
- `interrupt` requests cancellation. `stop` also waits for the exit report. Run blocking waits off the daemon event loop. Both are idempotent. Account for the exact generation once and call `retire` after persisting the result. A timeout, missing exit, open group or failed drain requires retaining claims and investigating. Never use a stored PID to recover a crashed daemon.

## Bounds and limitations

| Resource | Behavior |
| --- | --- |
| Terminal display | Two vt100 grids, 2–180 columns and 2–60 rows, zero scrollback. A cell in the locked implementation occupies 32 bytes. At the maximum, 21,600 visible cells occupy 691,200 bytes across the two grids. |
| Output | One shared history per run, capped at 128 KiB and 256 chunks. Each chunk is at most 16 KiB. Up to 16 viewers hold cursors. The last detach clears the ring. The model still consumes output. The 2 MiB history budget excludes kernel buffers, process RSS and caller-owned frame copies. |
| Control sequences | The [filter](../crates/runtime/src/filter.rs) handles split UTF-8, a subset of cursor movement, color, bracketed paste, cursor visibility and alternate screens. It drops clipboard controls, hyperlinks, device strings and unsupported escapes. Full color fidelity, complex graphemes, scrollback and exact redraw of arbitrary full-screen programs are unproven. |
| Managed stdout | A 64 KiB line limit including newline and at most 256 normalized events. Missing evidence, partial lines, invalid records, ambiguous usage or overflow cannot yield success. A held request needs an explicit human decision. The parser supports only the checked-in synthetic dialects. |
| Diagnostics | Drain stderr separately. Count bytes and retain zero raw diagnostic bytes. No model transcripts, credentials or terminal histories are written to disk. |
| Shutdown | Each child gets its own process group. The [supervisor](../crates/runtime/src/process.rs) observes exit without reaping, so the leader's PID remains reserved through the last group signal. Stop allows five seconds after SIGINT before escalation. Residual same-group children are stopped when the leader exits. Reap once, check group disappearance and bound the final output drain to one second. A viewer may retain the final screen after handles close. |

The tests exercise same-group descendants. A process that deliberately starts a new session can escape a process group. The fixture and scrubbed environment are not a sandbox. Keep arbitrary code and live provider launch disabled. The [BR-04 tests](../plan/REVIEW-BR-04.md) cover daemon recovery for guarded fixtures. Actual editor restart, terminal performance and live provider behavior need later verification.

## Runtime dependency review

The focused test command above exercises these additions with [locked dependencies](../Cargo.lock). Inspect `cargo metadata --locked --offline --format-version 1` and the build scripts before upgrading. Existing serde, serde_json and domain types remain shared.

| Dependency | License and purpose | Alternative considered |
| --- | --- | --- |
| portable-pty 0.9.0 | MIT. PTY creation, controlling terminal, child handles and resize. | Handwritten PTY setup would require platform-specific low-level code. |
| vt100 0.16.2 | MIT. Fixed grids, cursor state and alternate screen. | Raw byte replay can reissue device queries and clipboard controls. |
| nix 0.28.0 | MIT. Process groups, signals, nonblocking descriptors and fixture terminal flags. | Direct libc calls would require unsafe code. The version is shared with portable-pty. |
| rustix 1.1.6 | MIT or Apache-2.0, also offered under Apache-2.0 with LLVM exception. Wait without reaping on macOS and query the terminal dimensions. | Polling with `try_wait` would reap before final group cleanup. |
| thiserror 2.0.21 | MIT or Apache-2.0. Typed runtime failures with fixed display text. | Handwritten display and error implementations. |
| tempfile 3.27.0 | MIT or Apache-2.0. Disposable test directories only. | Manual naming and cleanup after test failures. |

The transitive terminal stack includes vte under Apache-2.0 or MIT and serial2 under BSD-2-Clause or Apache-2.0. The new dependencies require no service, remote worker or key. Cold package downloads remain separate from the network-denied check.
