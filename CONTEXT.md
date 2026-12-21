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

The [BR-03 runtime](docs/RUNTIME-GUIDE.md) is [integrated](plan/REVIEW-BR-03.md). Run `cargo test --locked --offline -p branchraft-runtime -p branchraft-providers -p branchraft-fixture-cli`. The only adapter runs an approved local fixture. One daemon-owned registry tracks project, run and generation. Attach viewers to existing sessions. Only the current foreground lease may write or resize. Detach keeps the child alive. Reconnect gives a partial redraw. Only a valid complete structured stream with a clean exit and confirmed closure can report success. Verification and approval remain separate.

The [BR-02 SQLite store](docs/STORE.md) and [runtime](docs/RUNTIME-GUIDE.md) are integrated at `3304a53` for BR-04 by owner request. The daemon serves one explicitly paired fixture project, `p1`, over a private Unix socket. Build the three binaries together. For client development see the [daemon protocol examples](fixtures/protocol/daemon.jsonl), captured after authentication with synthetic identifiers. Use a short, private `BRANCHRAFT_HOME` and `branchraft pair` before running `branchraft doctor`. Preserve the [store](plan/REVIEW-BR-02.md) and [runtime](plan/REVIEW-BR-03.md) evidence. Run `cargo test --offline --locked -p branchraft-store`. Run `cargo test --locked --offline -p branchraft-cli --test ipc` for the cross-process harness. Dispatch only fresh durable start receipts. An admitted run is `preparing` until the daemon commits the original writer lock identity. A missing or substituted lock after that point must keep recovery blocked. Never reuse an interrupted writer based on its PID. Keep live providers, extension work and Git automation out of this fixture-only daemon.

## Continue safely

Implementation has been requested starting at BR-01. Work in task-sized increments, keep development offline and update this file when the build entry points or contracts change. Check the handoff for the current implementation branch. At takeover, first inspect Git and the board. Reconcile stale claims with commits and checks, then follow [AGENTS.md](AGENTS.md). If the source repository is unavailable, ask for a source archive before making incompatible design choices. Never paste provider credentials, private prompts or raw terminal logs into handoffs.
