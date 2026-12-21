# Handoff · BR-04 integration

## Next session focus

Complete the hardened recovery and editor protocol checks for [BR-04](plan/FOUNDATION.md#br-04).

## Context

The owner requested integration of [BR-02](plan/REVIEW-BR-02.md) and [BR-03](plan/REVIEW-BR-03.md) and authorized pushing `work/br-04-daemon` after offline checks. Base `17108cf`. Parents `38dd005` and `916fdcb`. No change to main or either source branch. No uncommitted work at takeover.

## Progress

Combined all workspace members and rustix features. The resolved Cargo lockfile contains exactly the union of input package versions. Resolved README, board, handoff and portable context. Merge `3304a53` passed `bash scripts/check-offline-macos.sh` with 36 Rust tests, one doctest, nine Node tests and two clean protocol regenerations. Added v1 agent, console and watch records and regenerated TypeScript. Migration 004 distinguishes clean fixture exits from verified commits. 15 store tests, one doctest, five wire tests and nine Node tests passed, including an upgrade with an outstanding claim. Contract checkpoint `1665152`. Daemon and CLI now build. A private-home smoke run paired the host, checked doctor, created an agent, queued a task, launched a job and shut down. Server and host at `3e096a6`. All seven initial cross-process tests passed under `cargo test --locked --offline -p branchraft-cli --test ipc`. Confirmed the sandbox allows only Unix sockets under its test directory and rejects an outside socket and loopback bind. The first clean run at `d0dcfe1` passed 44 Rust tests, one doctest and nine Node tests. In progress in the store, daemon and IPC tests, migration 005 records a lock fingerprint before spawn. The substituted-lock regression passed. All nine IPC and 16 store tests plus the store doctest passed. Console coverage includes Unicode, raw mode, detach and terminal restoration, excluding Darwin’s transient PENDIN flag. Recovery checkpoint `84001c8`. The RPC and watch examples in `fixtures/protocol/daemon.jsonl` came from a local fixture session with identifiers replaced. Both codecs passed the shared corpus. The backlog test exercises 257 queued events and resumes at 258 after snapshot refresh. All 48 Rust tests, one doctest and nine Node tests passed under `npm run check:foundation`. The isolated rerun and review guide are pending. Independent review is outstanding.

Integrator owns the daemon, CLI, cross-process tests, wire contract and necessary store/runtime bridges. [Security](SECURITY.md), [protocol](docs/PROTOCOL.md) and [architecture](docs/ARCHITECTURE.md) govern this local fixture-only milestone. Dispatch only fresh starts and keep interrupted claims quarantined. Use [pinned tools](docs/FOUNDATION.md). On the original Mac use `source ../../work/br-tools/env.sh` from Bash at repository root.
