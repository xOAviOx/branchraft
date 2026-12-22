# Architecture decision record

These decisions set defaults for implementation. The owner may change them. Amend a consequential decision by adding a dated entry, linking the superseded one and naming the migration and tests. This record describes planned behavior.

| ID | Decision | Reason and trade-off | Revisit trigger |
| --- | --- | --- | --- |
| D01 | Desktop VS Code extension first, macOS as the initial test target. Use native editor terminals and a small typed webview. | Preserves the requested Facade workflow and avoids maintaining a second editor shell. A separate Tauri application and React dependency are deferred. | Demonstrated demand from users outside VS Code. |
| D02 | Independent Rust daemon with direct adapters and scoped MCP bridge. | Own process lifecycle, provider-neutral records and gate enforcement. More Rust work up front. A Facade backend is optional later, never required. | Profile integration cost after two CLI adapters. |
| D03 | One daemon owns PTYs. No separate keeper in v1. | Survives client disconnects without duplicating native handle takeover logic. Daemon failure requires recovery. | Repeated measured losses across daemon upgrades. |
| D04 | SQLite WAL, single writer, local Git and bounded artifacts. | Cross-process clients need one source of truth. No cloud service or vector database. Restrict to local filesystems. | Measured local contention or a new multi-machine requirement. |
| D05 | Offline fixture mode is default. Real providers and planning calls require explicit enablement. | Zero incremental project expense and reproducible tests. Live parity needs a separate trial. | Owner authorizes a new spending policy. |
| D06 | Structured job events drive automatic workflows. PTY output alone never proves completion. | Avoid brittle screen inference and confused approval prompts. Some interactive providers require manual submission. | Stable official structured integration becomes available. |
| D07 | Explicit write scopes, separate worktrees and tested local integration ref. | Reduces collisions and keeps the user's checkout intact. Undeclared edits require reconciliation. | Narrower symbol reservations have demonstrably reliable language support. |
| D08 | Approved behavior adapters and deterministic fixtures precede inferred semantic matching. | Practical counterexamples with inspectable evidence. Coverage starts narrow. | A benchmark shows candidate discovery improves recall without excessive false positives. |
| D09 | Require manual approval first. Later automation targets only the owned integration branch. | Clear responsibility and reversible local review. No background pushes or changes to protected branches. | Explicit owner request for a separately designed delivery workflow. |
| D10 | Model selection is explicable and price-aware. Unknown price is distinct from zero. | Avoid invented productivity and billing claims. No training pipeline at launch. | Sufficient comparable outcomes for a validated routing experiment. |
| D11 | 2026-12-21 · [Fixture-only pairing and guarded launch](DAEMON.md#ownership-and-recovery) for BR-04. | Explicit private homes isolate local tests. Migrations 004 and 005 separate exit from verification and bind the launch to a specific writer lock. [Recovery tests](../tests/ipc/daemon.rs) require the original lock. | Use OS-backed secrets for the editor and design provider-specific recovery before admitting live work. |
| D12 | 2026-12-22 · [Detached worktrees and private snapshots](WORKTREES.md) for BR-06. | Reserve every literal claim with the ownership record before Git runs. Verify the exact new private ref before releasing claims. Keep uncertain work for inspection. | Require proof of process termination before wiring live writers. Combined checks and local promotion remain BR-11. |
| D13 | 2026-12-22 · [One approved fixture plan per private project](PLANS.md) for BR-07. | The CLI approves an immutable graph. Each manual dispatch uses a checked Git base and one transaction. Only scoped MCP grants can call agent tools. | Revisit multiple simultaneous plans, recovery of external processes and editor controls when real adapters and verification are available. |

### Open decisions that do not block the first task

Use Branchraft as the working name. Distribution license, marketplace publisher, non-macOS support and automatic rule discovery remain open. Do not publish, choose a commercial dependency or introduce a hosted service without a separate owner decision.
