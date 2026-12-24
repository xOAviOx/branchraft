# Branchraft · Portable context

**Give this file to an AI that has no chat history.** The repository is [xOAviOx/branchraft](https://github.com/xOAviOx/branchraft). It is private. A recipient without access needs a source archive of the working branch, including the Markdown files. This file captures stable intent. Read [HANDOFF.md](HANDOFF.md) for the latest checkpoint and [plan/BOARD.md](plan/BOARD.md) for live task status.

## Owner's brief

Build a local alternative in the same interaction style as Facade Code. A narrow list of agents, quick launch and resume actions, editable names, pinning, filtering and real terminal tabs beside code are the primary interface. All extra information must be reachable without replacing that layout with a dashboard. Keep the project usable by one developer on a Mac with zero incremental software and infrastructure spend. Users may later connect AI subscriptions they already have. An agent taking over must not need a specific model, vendor account or the original conversation.

## The five capabilities

1. Prevent overlapping assigned work through declared write scopes, atomic path claims and separate Git worktrees. Detect undeclared and semantic overlap before integration. A worktree is not a security boundary.
2. Recommend an available provider and model using capability requirements, opt-in policy, known price, recent verified outcomes and duration. Show the reason. Allow a manual choice within policy.
3. Share accepted project decisions, conventions, unresolved questions and task evidence across providers. Keep untrusted suggestions separate. Retrieve only relevant, current context.
4. Run task checks and combined-tree tests, return small reproducers, retry within explicit limits, then promote the exact verified commit locally. Initial promotion needs human approval. Later automation is restricted to low-risk changes.
5. Measure cost and productivity by run and provider. Distinguish measured token counts, estimates, sourced charges and missing data. Include repairs in the cost of accepted work.

## The differentiator to test

Counterexample is the verification subsystem. Different agents can implement a single business rule in unrelated files and pass all local tests. Start with a developer-approved mapping between two observable outputs. Exercise both with identical valid inputs. A disagreement triggers a concrete product question. Agreement can also be wrong, so check an independent approved policy when it exists.

For example, the cart and checkout disagree for a $100 order with a one-cent coupon. In the agreed fixture, 11 of 42 carts disagree. Both implementations can agree on all 42 yet both fail 11 policy cases. The [reproduction spec](docs/COUNTEREXAMPLE.md) contains the complete fixture. An earlier standalone demo outside this repo informed the design. The fixture is self-contained.

## Architecture in one minute

- One Rust daemon per local user, reached over a private Unix socket. It owns SQLite, processes, terminals, scheduling, Git operations and events. Its clients are a TypeScript VS Code extension, a small CLI and a scoped MCP bridge. No central service.
- One **agent** is a named worker. One **task** is a requested outcome. One **run** is a single provider attempt in a worktree. A **candidate** binds frozen changes, integration head, policy and checks. A provider session ID is never the identity of a task.
- Interactive PTY sessions and structured one-shot jobs are separate modes. Only supported structured jobs may enter automated verification. Native permission prompts stay with the user.
- The target offline fixtures cover the entire launch-to-merge path. No required paid APIs, hosted CI, paid signing, cloud database, vector service, remote machine, telemetry or external model for routing. Never assume subscription use is unlimited or free.
- Build an independent implementation. Reference revision `961eb534761c09d259f5114c4e3ecfb1e046019d` of Facade was inspected for UX and architecture. No Facade installation or private API dependency.

## Build entry points

The [BR-01 foundation](docs/FOUNDATION.md) merged in PR #1. The workspace pins Rust 1.100.1 and Node 24.24.0. With warm caches run `npm run check:foundation`. Use `npm run generate` to derive JSON Schema and TypeScript definitions from Rust. The original `npm run --silent fixture` exercises the in-memory protocol.

The [SQLite store](docs/STORE.md) and [terminal runtime](docs/RUNTIME-GUIDE.md) were integrated at `3304a53`. The [BR-04 daemon and CLI](docs/DAEMON.md) run one built-in project, `p1`, per private home. Build with `cargo build --workspace --bins --locked --offline`, select a fresh short `BRANCHRAFT_HOME` outside the checkout and use `target/debug/branchraft pair` before `target/debug/branchraft doctor`. The editor uses a separate verifier, Workspace Trust and VS Code SecretStorage. Live providers and Git promotion stay disabled.

For client work use the [v1 examples](fixtures/protocol/daemon.jsonl) and [protocol](docs/PROTOCOL.md). Snapshot first, watch from its cursor on a second connection and resync on gaps. Only a foreground viewer may type or resize. Detach preserves the session. Reconnect with a partial redraw and never replay input. Preserve operation keys on retries. Dispatch only fresh admissions after recording lock identity. A missing or substituted lock after arming must keep recovery blocked. Exit never grants approval.

Run `cargo test --locked --offline -p branchraft-cli --test ipc` for the socket harness. Use `bash scripts/check-offline-macos.sh` on a clean committed tree for the full isolated build. The [BR-04 review](plan/REVIEW-BR-04.md) links the store and runtime evidence.

For BR-05, snapshots order runs oldest first. Query `run.output` with the exact managed run and generation for normalized read-only records, including after restart. Editor pairing uses a SecretStorage capability over a private pipe. Migration 006 retains only managed facts.

Use `npm run build:editor` to bundle the host, sidebar and the three fingerprinted Rust binaries. The BR-05 editor targets VS Code 1.105+ on macOS. See the [visual spec](docs/UI.md), [pinned Facade study](docs/FACADE.md) and [test obligations](docs/TESTING.md). Use only trusted local fixture workspaces. Keep secrets, process control, terminal input and raw protocol frames out of the webview.

The [BR-06 library](docs/WORKTREES.md) uses a detached Git worktree per attempt. It is currently limited to synchronous local fixtures and has no editor or provider entry point. Read [the Git protocol](docs/GIT.md) and [data contract](docs/DATA.md) before changing ownership, claims or snapshot behavior. Migration 007 binds each managed Git run to an ownership token, path, directory identity and phase. Run `cargo test --locked --offline -p branchraft-git` against disposable repositories. Only a fresh admission returns a writer. Inspect both rename endpoints before freeze. A held writer keeps its claims, and reconciliation never retries a Git write. A frozen snapshot enters checking. No integration branch is moved. Keep changes in the source checkout untouched.

BR-06 review added protections for hidden source edits, managed roots inside linked checkouts and changed dirty observations on retry. BR-07 builds on this corrected Git admission path.

Migration 008 adds durable plan revisions, child proposals, stop reasons, heartbeats and inbox delivery. The [shared plan frames](fixtures/protocol/plans.jsonl) exercise both Rust and TypeScript. The generated v1 contract adds closed `plan.action` and `tool.call` envelopes. Enable them only through the corresponding authenticated principal.

Use a separate paired CLI fixture home for [BR-07 planning](docs/PLANS.md). Run `cargo test --locked --offline -p branchraft-cli --test ipc planning_bridges` to reproduce two real MCP sessions. Only a human can approve a plan or child. The VS Code sidebar still uses the earlier fixture workflow. The shipping fixture is in [shipping.json](fixtures/plans/shipping.json). The daemon owns the queue and a synthetic repository. The MCP bridge exchanges a short-lived ticket for a run identity.

Compatible frozen dependencies are combined in a temporary Git index before admission. Only matching parent OIDs can spend a plan attempt. Keep the writer bridge initialized during work. Four missed five-second heartbeats fence the run. A suspect run keeps its claims until explicitly frozen. A frozen result never approves a candidate.

The [BR-07 review](plan/REVIEW-BR-07.md#br-08-takeover-review) tightened inbox delivery. A recipient must retrieve the full page of verified message bodies before acknowledgment.

The [BR-08 provider library](docs/PROVIDERS.md) supports synthetic Codex and Claude profiles. The daemon and editor use only the built-in fixture. All live versions stay disabled and unverified. See [BR-08 checks](plan/REVIEW-BR-08.md) and [D14](docs/DECISIONS.md).

For provider work use the [measurement types](crates/domain/src/meter.rs). Input includes both cache buckets and output includes any reported reasoning. A missing resumed baseline leaves the attempt allocation unknown. Validate cumulative fields against their last known values across gaps without filling missing amounts. Managed prompt bytes go through the bounded stdin pipe.

Migration 009 stores normalized observations. The paired CLI exposes `branchraft usage RUN GENERATION` through the read-only `run.usage` method. Token counts and estimated micro-USD travel as nullable decimal strings. No measurement creates a confirmed charge.

The offline profiles accept only [the checked-in executable shim](fixtures/providers/shim.sh). Use `cargo run --locked --offline -p branchraft-providers --example provider_replay` for a synthetic usage walkthrough. No installed provider is invoked.

The [BR-09 walkthrough](docs/MEMORY-GUIDE.md) exercises [runtime memory](docs/MEMORY.md) on the CLI planning fixture. Keep agent suggestions separate from accepted policy. Bind each attempt to exact fact revisions. Treat exported context as untrusted data. Never import repository Markdown or private session logs automatically.

[Migration 010](crates/store/migrations/010_memory.sql) binds private fact revisions, per-page acknowledgments and historical dependencies to a planned run. A human must explicitly supersede an approved revision. A change invalidates affected candidates without granting new authority. Legacy snapshots keep their own decision view.

For planning CLI homes, use `branchraft plan suggest TASK KEY` with a JSON draft on stdin, then `plan review 0 KEY` and `plan decide NAME REV approve KEY`. The agent can read and acknowledge exact page digests with `read_briefing` and `ack_briefing`. The owner can render a local Markdown preview with `branchraft plan handoff TASK KEY`. A preview never launches a replacement. `plan purge_preview KEY` lists the local counts and retained run IDs without deletion. A writer heartbeat signals `briefing_required` after an effective change. See [BR-09 evidence](plan/REVIEW-BR-09.md) and [D15](docs/DECISIONS.md). See the [shared frames](fixtures/protocol/memory.jsonl) and [memory tests](tests/memory/flow.rs).

On BR-09 review the memory filter was tightened for spaced credentials and path delimiters. An older rule marked `needs_review` requires an owner decision before the writer can acknowledge the page. Reopening a plan refreshes affected page digests.

BR-10 passed [acceptance review](plan/REVIEW-BR-10.md) on `work/br-10-routing`. The integrated BR-11 through BR-15 fixture release is on `work/br-11-delivery`. The [routing and attribution contract](docs/ROUTING.md) uses synthetic profiles on the approved fixture plan. Never enable live inference by selecting a profile or entering billing evidence.

Use `cargo test --locked --offline -p branchraft-policy --test routing` for the numeric example. The [profiles](fixtures/cost/profiles.json) are deliberately synthetic. Scores use integer millionths. Rate cards quote micro-units per million tokens. Unknown price must stay unknown.

Use the [routing walkthrough](docs/ROUTING-GUIDE.md) or `cargo run --locked --offline -p branchraft-policy --example cost_replay`. Comparable history is local to one project and class, ordered by finish time. An untimed outcome uses start as its lower bound. A frozen tree or cancellation gives no acceptance credit.

The [ledger replay](tests/routing/ledger.rs) selects whole tasks by first assignment and includes late corrections. Count final accepted work once, attribute attempt spend to each profile and include the entire task in accepted cost. Estimates and account-only charges stay separate. Missing bills, mixed currencies or an empty denominator keep cost per acceptance unknown.

[Migration 011](crates/store/migrations/011_routing.sql) stores preferences, run decisions, finish times and append-only invoice corrections. Use `plan route TASK KEY` to inspect and `plan configure TASK POLICY [PROFILE|- [CAP_USD_MICROS]] KEY` to change a queued task. A held route cannot reserve a worktree. Use `plan costs KEY` to get run IDs, `plan receipt RUN KEY` for the original ranking and `plan charge KEY` for a human-entered receipt on stdin. The [wire fixtures](fixtures/protocol/routing.jsonl) show the closed fields. No new MCP tools.

A restart regression in [the store](crates/store/src/database.rs) keeps a duplicate writer descriptor open across shutdown. Explicit unlock follows SQLite close and preserves exclusion while the writer is active. Never delete a lock file to bypass ownership.

The completed [delivery assignments](plan/checkpoints/BR-11-15.md) used separate local worktrees from `341af12`. The integrator owns the combined feature branch, shared types, migrations, acceptance checks and release rehearsal. Only the shipping fixture may use reviewed bundled implementations. A human decision on a shipping rule never implies approval of a commit.

The paired host uses `plan.action` with `action: delivery` and a closed [delivery command](crates/domain/src/delivery.rs). Run grants remain restricted to `tool.call`. Never accept arbitrary ref paths, shell fragments or check outcomes from clients. BR-11 checks only the private shipping repository. Git resolves a detached tree from each snapshot’s own base.

[Migration 012](crates/store/migrations/012_delivery.sql) records immutable candidate evidence, reviewed memory versions, per-command receipts, integration ownership and promotion intents. The [delivery store](crates/store/src/delivery.rs) binds approval to the manifest. The [orchestrator](crates/orchestrator/src/delivery.rs) checks registry and head freshness again before promotion. The [trusted shipping runner](crates/checks/src/lib.rs) executes only reviewed source variants with network denied. [The editor journey](tests/journey/shipping.mjs) exercises the paired interface. Live provider compatibility remains unverified. The [board](plan/BOARD.md) marks all 15 offline fixture milestones complete, with [review evidence](plan/REVIEW-DELIVERY.md).

The [delivery walkthrough](docs/DELIVERY-GUIDE.md) and [combined review](plan/REVIEW-DELIVERY.md) cover BR-11 through BR-15. Use `npm run demo:fixture` for the focused editor journey and `npm run package:local` for the offline VSIX rehearsal. Run installer and GUI tests sequentially. The normal daemon executes only bundled trusted fixtures. Unknown real billing evidence stays unknown. Reopening a completed local promotion records its result without advancing the ref again.

After the offline delivery was pushed, the owner authorized merging the reviewed feature into GitHub main. Earlier instructions to preserve the old remote main applied to the build phase. Read the current GitHub and local refs before further work. The validated implementation and local package remain tied to `100e4d1`.

## Continue safely

Implementation has been requested starting at BR-01. Work in task-sized increments, keep development offline and update this file when the build entry points or contracts change. Check the handoff for the current implementation branch. At takeover, first inspect Git and the board. Reconcile stale claims with commits and checks, then follow [AGENTS.md](AGENTS.md). If the source repository is unavailable, ask for a source archive before making incompatible design choices. Never paste provider credentials, private prompts or raw terminal logs into handoffs.
