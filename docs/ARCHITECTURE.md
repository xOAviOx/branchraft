# System architecture

The smallest useful deployment is one local daemon, one editor extension and Git. The same daemon supports a CLI for testing and a restricted MCP process for communication. There is no HTTP server, public port, managed queue or hosted user database.

~~~mermaid
flowchart TB
  subgraph Editor["VS Code"]
    W[Sidebar webview] <-->|Typed UI intents| E[Extension host]
    T[Editor terminal] <-->|Pseudoterminal| E
  end
  E <-->|Unix socket| D[Local Rust daemon]
  C[CLI client] <-->|Unix socket| D
  D --> S[Scheduler and policy]
  S --> R[Session workers]
  R --> P[Fixture or enabled provider]
  P <-->|stdio| M[Scoped MCP bridge]
  M <-->|Unix socket| D
  S --> G[Git worktrees]
  G --> V[Candidate verification]
  V --> Q[Promotion queue]
  D <-->|One writer| DB[(Project records in SQLite)]
~~~

## Ownership map

The following is the target workspace. Folder names define ownership for the [task board](../plan/BOARD.md). The [BR-01 foundation](FOUNDATION.md) implements domain, wire, fixture and client contract pieces. Other modules remain design targets.

| Future path | Public responsibility | Must not own |
| --- | --- | --- |
| `crates/domain` | IDs, state transitions, task and evidence types, scope algebra | I/O, provider names |
| `crates/wire` and `protocol/` | Envelopes, versioned schema, generated TS types and fixtures | Execution policy |
| `crates/store` | SQLite, migrations, transactional record changes, event log, replay, queries | Git or subprocess calls |
| `crates/runtime` | PTYs, child groups, stdio jobs, cancellation, terminal subscribers | Provider-specific heuristics |
| `crates/providers` | Launch profiles, probes, session support and event normalization | Choosing the winning model |
| `crates/git` | Owned worktrees, diffs, immutable snapshots, integration refs and recovery journal | Approval policy |
| `crates/policy` | Assignment scoring, limits, verification requirements, rule retrieval, accounting | Process execution |
| `crates/checks` and `tools/probes` | Trusted check definitions, runner, canonical observations, evidence | Approval or updating refs |
| `crates/orchestrator` | Task graph, scheduler, holds, repair transitions, actor authorization and queue | UI, raw provider parsing |
| `crates/daemon` | Composition, request dispatch, authenticated socket, project actors and shutdown | Business logic in handlers |
| `crates/cli` and `crates/mcp` | Human CLI and limited agent-facing stdio client | Direct database access |
| `extension/src/{host,panel,terminal}` | VS Code integration, view model, accessible DOM, editor terminal binding | Policy decisions or credentials in the page |
| `fixtures/`, `tests/`, `scripts/` | Fake CLIs, example repositories, protocol vectors, local checks and packaging | Live provider account dependencies |

The domain layer is independent. Wire and leaf libraries depend on domain. Orchestrator consumes domain ports and library APIs. Daemon supplies implementations. Clients depend on wire. Use Cargo packages prefixed `branchraft-`, binaries `branchraftd`, `branchraft` and `branchraft-mcp`. Start small with these logical boundaries. Create a crate only when its task begins. Generate TS types from the wire schema and review the output. Use one application lockfile per toolchain.

## Execution and consistency

One daemon per user accepts concurrent client connections. A per-repository event loop serializes state-changing messages. A dedicated DB worker serializes short transactions. No transaction or project mutex is held across process launch, test execution or agent I/O. Use bounded channels. Tag callbacks with run ID and attempt generation so an expired worker cannot overwrite newer state.

1. A trusted client registers a local repository by canonical Git common directory and worktree identity. Assign an opaque project ID per common directory. Linked worktrees share the project. Clones and remote URLs never silently share data.
2. Validate a plan, freeze an approved revision and dispatch ready tasks. A transaction reserves paths and capacity, records the route and memory revisions and enqueues a preparation operation.
3. A worker creates an owned worktree from an explicit Git commit, starts the configured executable in that directory and returns events. Interactive and managed modes use distinct I/O paths. Persist the typed record before notifying clients.
4. Stop all writers before snapshotting. Inspect actual changes against declared scope. Record the immutable result, run task checks, then construct a combined candidate from a known integration head. Run combined checks against that candidate. Recompute gates if any proof input changes.
5. Show a decision or an eligible promotion. Advance only the owned local integration ref, through the [Git protocol](GIT.md). Record outcome, evidence and usage. Release reservations only after the worker has stopped and changes have been preserved.

## Process lifetime

The extension starts or connects to the daemon after workspace trust. A user-owned file lock elects one daemon. A handshake checks protocol support and identity. A losing starter reconnects. Closing VS Code detaches views. Running workers, pending decisions and integration operations are durable records. Keep the daemon alive while a worker, active client or operation exists. Idle shutdown after 60 seconds is permitted once state is flushed.

A daemon crash can end a terminal. V1 does not adopt a PTY using a stored PID. Reconcile intents, mark uncertain workers interrupted, quarantine affected paths, recover frozen work and offer a fresh attempt or native provider resume when verified. If a child may be alive, require confirmation of termination before reassigning. Distinguish this from a dropped editor connection, which only requires snapshot replay.

## Initial operating limits

Two active managed jobs per project and four provider processes total by default. Reserve one verification slot per project. One active promotion per repository. Bound oldest-first admission with dependency readiness and explicit pause. Start with one task per agent at a time. Backpressure rejects new starts with a visible reason. Slow subscribers get a resync notice instead of unbounded queues. Expose configuration locally and measure before increasing defaults.

See [protocol](PROTOCOL.md), [storage](DATA.md), [runtime](RUNTIME.md), [coordination](SCHEDULER.md) and [security](../SECURITY.md).
