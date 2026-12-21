# Handoff · BR-04 integration

## Next session focus

Run `bash scripts/check-offline-macos.sh` on the resolved merge before composing [BR-04](plan/FOUNDATION.md#br-04).

## Context

The owner requested integration of [BR-02](plan/REVIEW-BR-02.md) and [BR-03](plan/REVIEW-BR-03.md) and authorized pushing `work/br-04-daemon` after offline checks. Base `17108cf`. Parents `38dd005` and `916fdcb`. No change to main or either source branch. No uncommitted work at takeover.

## Progress

Combined all workspace members and rustix features. The resolved Cargo lockfile contains exactly the union of input package versions. Resolved README, board, handoff and portable context. The combined offline gate and IPC work remain pending. Independent review is outstanding.

Integrator owns the daemon, CLI, cross-process tests, wire contract and necessary store/runtime bridges. [Security](SECURITY.md), [protocol](docs/PROTOCOL.md) and [architecture](docs/ARCHITECTURE.md) govern this local fixture-only milestone. Dispatch only fresh starts and keep interrupted claims quarantined. Use [pinned tools](docs/FOUNDATION.md). On the original Mac use `source ../../work/br-tools/env.sh` from Bash at repository root.
