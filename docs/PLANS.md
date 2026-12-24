# BR-07 · Local plans and scoped agent tools

Use a private CLI fixture home on macOS with the [pinned tools](FOUNDATION.md). The daemon opens a separate synthetic Git repository for planning under that home. It uses the existing store and a separate project identity. No repository path, shell command, account, hosted runner or provider key is accepted. VS Code keeps its existing panel and terminal workflow. This packet adds the CLI and MCP paths.

## Try the shipping scenario

The [sample plan](../fixtures/plans/shipping.json) gives two fixture agents independent paths. The following starts a new private home and proposes the graph for inspection. Use a fresh home per plan. No action runs a live AI.

~~~sh
cargo build --workspace --bins --locked --offline
export BRANCHRAFT_HOME="$(mktemp -d /private/tmp/br-plan.XXXXXXXX)"
target/debug/branchraft pair
target/debug/branchraft plan shipping proposal
target/debug/branchraft plan status preview
~~~

Review both tasks, declared paths, dependencies, trusted check names and limits. To approve the example, run the following block together. The last argument of a mutation is its retry key. Reusing a dispatch key returns that assignment. Use a fresh key for another task.

~~~sh
target/debug/branchraft plan approve shipping-v1 1 approve1
target/debug/branchraft plan dispatch first
target/debug/branchraft plan dispatch second
target/debug/branchraft plan status running
target/debug/branchraft plan freeze cart done1
target/debug/branchraft plan freeze quote done2
target/debug/branchraft plan status handoff
target/debug/branchraft shutdown
~~~

These synchronous fixture writers do no coding by themselves. Freezing a fresh worktree produces an empty delta. To try the actual two-agent message exchange, run the automated walkthrough below. It initializes two real stdio bridges, retries delivery, reads the other inbox and retries an acknowledgement.

~~~sh
cargo test --offline --locked -p branchraft-cli --test ipc planning_bridges
cargo test --offline --locked -p branchraft-orchestrator --test coordination
~~~

## Plan controls

| Operation | Expected behavior |
| --- | --- |
| `plan shipping KEY` | Stage revision one. A custom graph can use `branchraft rpc` with `plan.action`, `params.action` set to `propose` and `params.plan` matching the sample. |
| `plan status KEY` | Show the normalized plan, queue, proposed children, reasons, attempt count, OIDs and untrusted reports. This is a read. Use the output as a local handoff after a quota stop. Inspect before sharing. |
| `plan approve PLAN REV KEY` | Approve the exact stored revision. An edit to a draft requires the next revision and fresh approval. One approved plan per fixture home. |
| `plan dispatch KEY` | Select one ready task by oldest queue time then stable ID. Reserve claims, a slot and an attempt in the same transaction. The host explicitly requests each dispatch. |
| `plan pause KEY` and `plan resume KEY` | Gate new assignments. An expired wall budget cannot resume. |
| `plan approve_child TASK KEY` | Approve a specific immutable proposal. Children wait for a frozen parent. Overlapping siblings run in approval order. |
| `plan revoke TASK KEY` | Invalidate all outstanding grants for this attempt. Any new grant requires another authenticated host request. |
| `plan cancel TASK KEY` | Cancel queued children and request a stop for each active writer. Grants lose authority immediately. |
| `plan freeze TASK KEY` | Consume the single fixture writer and preserve the validated local snapshot. Perform this once per active task after cancellation or quota. A normal freeze advances to checking. A cancelled task remains cancelled. Suspect and quota stops become blocked. |

The [graph validator](../crates/orchestrator/src/graph.rs) accepts one to 32 tasks, one to 16 literal writes each, task kinds `ui`, `logic` and `test`, and checks from the built-in fixture allowlist. No command strings run. `auto` maps to the task ID as a fixture agent. Maxima are two parallel jobs per project, four across the store, 64 attempts, 3,600 wall seconds and at most one proposed repair. No automatic repairs run. Cycles, duplicate IDs, unknown dependencies, external inference and unsafe scopes fail before approval. Overlap adds explicit predecessor edges visible in the proposed graph.

A dependency must supply a verified private snapshot. [Git](../crates/git/src/snapshot.rs) reads frozen refs, computes a common ancestor and combines compatible trees in a temporary index. Conflicts stop admission. A candidate base and its parents are checked against the [store](../crates/store/src/plans.rs) before the attempt spends capacity. No integration ref moves. The original baseline and detached snapshots are retained.

## Scoped MCP

For an active task, `branchraft mcp cart` or `branchraft mcp cart reader` starts a local [stdio bridge](../crates/mcp/src/main.rs). Use the trusted CLI to issue a session. Never give a provider the CLI pairing file. The client must complete [MCP initialization](https://modelcontextprotocol.io/specification/2025-06-18/basic/lifecycle) and send `notifications/initialized` before [tool discovery or calls](https://modelcontextprotocol.io/specification/2025-06-18/server/tools). Version `2025-06-18`, UTF-8, one JSON-RPC message per line, maximum 1 MiB. Send an empty arguments object for tools with no parameters.

The daemon exchanges a single-use five-minute ticket for a connection bound to the fixture project, run, generation, permission level and revocation epoch. The cleared bridge environment carries only the private home and temporary ticket. [Run connections](../crates/daemon/src/main.rs) can send only `tool.call`. The scoped bridge never receives the human token. See [security](../SECURITY.md) for the same-user limitation.

- Readers can use `list_teammates`, `read_inbox`, `read_briefing` and `search_memory` for their own task group. The inbox supplies stable message IDs for application-level deduplication. Delivery and acknowledgement are separate. Reading again before acknowledgement returns the same outstanding item.
- Writers can also use `send_message`, `ack_message`, `request_task`, `propose_memory`, `ack_briefing`, `report_result` and `quota`. Mutations require a stable key. Messages are limited to 8 KiB, stored as private expiring artifacts and never typed into a terminal. Each page returns at most twelve outstanding messages. Common credential patterns are rejected. Use synthetic content only.
- Each parent can propose two children at depth one. Scopes and checks must be subsets. A request reserves nothing. The host approves each proposal separately. Memory suggestions remain proposed, and a report cannot pass a gate.
- An initialized writer bridge sends a heartbeat every five seconds. Four missed beats or a wall limit fence the attempt. Keep the bridge open for longer sessions. A reader cannot renew a writer. A quota signal pauses dispatch and retains evidence. No account switch occurs.
- On restart an interrupted writer remains held for inspection. A matching published snapshot can reconcile via the [worktree journal](WORKTREES.md). Never automatically relaunch, delete or release an uncertain writer.

For owner review, acknowledgement gates and local export see [BR-09 shared memory](MEMORY-GUIDE.md). See [BR-10 routing](ROUTING-GUIDE.md) for automatic profile selection at manual dispatch and per-task caps. The [integrated delivery fixture](DELIVERY-GUIDE.md) adds trusted checks, owner approval, local promotion and the compact editor surface. Live provider processes remain disabled.
