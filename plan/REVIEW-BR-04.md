# BR-04 · Integration and review evidence

**Ready for independent review.** Branch `work/br-04-daemon` includes [BR-02](REVIEW-BR-02.md) and [BR-03](REVIEW-BR-03.md). Their records describe the original branches. The owner requested integration on this feature branch. Main remains separate.

## Change history

- Base `17108cf`. Merge `3304a53` retains both parents `38dd005` and `916fdcb`. Reconciled Cargo.toml, Cargo.lock, README, the board, handoff and portable context. The merge retained both dependency sets and passed the clean offline gate with 36 Rust tests, one doctest and nine Node tests.
- `1665152` adds the v1 agent, watch, diagnostics and console types, generated clients, durable agent and run records and migration 004.
- `3e096a6` connects the [daemon](../crates/daemon/src/main.rs), [engine](../crates/daemon/src/engine.rs), [terminal control](../crates/daemon/src/terminal.rs) and [CLI](../crates/cli/src/main.rs). `d0dcfe1` adds the initial [process tests](../tests/ipc/daemon.rs).
- `84001c8` binds writer identity before dispatch in migration 005, enforces capacity before admission and exercises console restoration and missing or replaced lock recovery.
- Verified implementation `fc26d3b` includes the [shared client frames](../fixtures/protocol/daemon.jsonl) and watch backlog test. See the [walkthrough and dependency review](../docs/DAEMON.md).

## Checks performed

macOS arm64, Rust and Cargo 1.100.1, Node 24.24.0 and npm 11.21.3. All test children used local fixture code. No AI subscription, external provider, hosted CI or paid service was used by the build.

| Check | Observed result |
| --- | --- |
| `npm run check:foundation` | Passed formatting, Clippy with warnings denied, 48 Rust tests, one store doctest, docs, generated contract drift, strict TypeScript, nine Node tests and byte-exact in-memory replay. |
| `bash scripts/check-offline-macos.sh` | Passed on a fresh local clone of `fc26d3b` with warm caches. Network denied except disposable test Unix sockets. Both regeneration passes left a clean tree. Separate sandbox probes rejected a loopback bind and an out-of-scope Unix socket. |
| Rust test breakdown | 10 IPC, 16 store, 8 fixture process, 4 runtime, 1 provider, 5 wire and 4 domain tests. |
| CLI walkthrough | Paired a fresh home, created, renamed and pinned an agent, attached twice to a terminal, exchanged Unicode on each attachment, detached, stopped the run, replayed a managed launch and shut down. The final snapshot contained one cancelled and one exited run. |
| Editor examples | Collected 33 post-authentication RPC, watch and terminal records using the built CLI, substituted synthetic IDs and checked byte round trips in Rust and TypeScript. Both codecs reject extra project paths, missing input leases, generation zero and numeric watch cursors. |

## Acceptance evidence

- **T02** · Concurrent clients observed one instance and a single durable mutation. A lost reply replayed once. Different payloads, stale revisions and incompatible hello versions failed. A subscriber 257 events behind refreshed its snapshot at 257 and received 258 on the next change.
- **T03** · The store suite covers migration, backup, restore and pre-spawn interruption. Replaying a completed managed start after daemon restart preserved one run. A killed daemon yielded an interrupted run. A held lock, a missing path and a copy with identical bytes each prevented release. Restoring the original free lock allowed durable revocation and release without discarding a draft.
- **T04** · Two PTYs exercised input routing, foreground transfer, resize and reconnection. The CLI attached through another real PTY, sent Unicode and detached with Ctrl+]. The test verified termios restoration apart from the transient Darwin PENDIN indication. Actual VS Code lifecycle and tab deduplication belong to BR-05.
- **T16 socket scope** · Tested unauthenticated and wrong-project requests, private modes, symlinks, invalid UTF-8, duplicate fields, oversize frames, path injection, control characters and HTML in names. Checked that an invalid credential did not appear in the reply. Cross-user login testing and editor trust UI remain outside this harness.

## Review boundaries

Only the trusted fixture may run. The private home pairs a local capability and sibling binary fingerprints. OS credential storage, arbitrary workspaces, provider-specific recovery, live agents, Git worktrees, verification and promotion are separate milestones. Unknown lock identity keeps the project blocked. Neither process exit nor a fixture report approves work. No claim of protection against malicious code running as the same user.

Review the two-parent integration, the claim and receipt transaction, crash recovery and the wire fixtures. Reproduce the isolated gate on the branch tip before integration. No independent sign-off or main-branch merge is recorded here.
