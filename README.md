# Branchraft

Branchraft is building a local VS Code experience for running coding agents side by side, coordinating edits and testing their combined work.

**Try the [VS Code panel](plan/REVIEW-BR-05.md) or [local CLI](docs/DAEMON.md).** Create and pin an agent, open a terminal, detach and reconnect, or run a structured fixture job. The daemon connects the [SQLite store](docs/STORE.md) and [terminal runtime](docs/RUNTIME-GUIDE.md) over a private Unix socket.

The [BR-06 Git library](docs/WORKTREES.md) reserves paths, isolates writers in worktrees and freezes local snapshots. Run `cargo test --locked --offline -p branchraft-git` to try it in temporary repositories. The editor still runs fixtures. Live AI and automatic integration remain disabled.

**Try [BR-07 coordination](docs/PLANS.md).** Propose a shipping plan, approve its exact revision and dispatch independent tasks into isolated worktrees. Use the local CLI or run `cargo test --offline --locked -p branchraft-cli --test ipc planning_bridges` to verify that two fixture agents exchange a message over MCP.

**Replay [BR-08 provider usage](docs/PROVIDERS.md).** Run `cargo run --offline --locked -p branchraft-providers --example provider_replay` to see how synthetic Codex and Claude results are counted across retries and resume. The paired CLI can also read a stored fixture run with `branchraft usage RUN GENERATION`.

**Try [BR-09 shared project memory](docs/MEMORY-GUIDE.md).** Review a proposed shipping rule, share the approved revision with two fixture agents and generate a private Markdown handoff after a quota stop. The [memory tests](tests/memory/flow.rs) also cover stale briefings and restart.

**Try [BR-10 routing and costs](docs/ROUTING-GUIDE.md).** Run `cargo run --locked --offline -p branchraft-policy --example cost_replay` to see a policy change the winning profile and a late receipt resolve the cost of a repair. The paired planning CLI can save a choice, hold an over-budget assignment and record invoice corrections. The demo uses synthetic data throughout.

**Run the [integrated delivery flow](docs/DELIVERY-GUIDE.md).** BR-11 through BR-14 combine task checks, Counterexample, owner decisions, bounded repairs and promotion to a private local ref. `npm run demo:fixture` walks through the shipping example in VS Code. [Local packaging](docs/RELEASE.md) builds an offline macOS arm64 VSIX.

This is the offline fixture release. Live AI accounts and general repository execution remain future integrations.

## Run the foundation

Use Rust 1.100.1 and Node 24.24.0. See [setup, pinned tools and cache instructions](docs/FOUNDATION.md) before the first run. From a checkout with warm caches, run the following.

~~~sh
npm ci --offline --ignore-scripts --no-audit --no-fund
npm run check:foundation
cargo test --locked --offline -p branchraft-store
npm run --silent fixture -- --serve < fixtures/protocol/requests.jsonl
~~~

The final command uses an in-memory peer. It retries a task and a launch using the same operation keys. The final snapshot contains one assigned task and one run. Nothing connects to an AI account. The [protocol review](plan/REVIEW-BR-01.md) and [storage review](plan/REVIEW-BR-02.md) list covered checks and remaining work.

Run `cargo test --locked --offline -p branchraft-fixture-cli --test runtime` for the [BR-03 process tests](plan/REVIEW-BR-03.md). These launch only the local fixture in temporary directories.

## Start here

| If you want to… | Open |
| --- | --- |
| Give another AI the project brief | [Portable project context](CONTEXT.md) |
| Continue from the previous session | [Handoff](HANDOFF.md) → [agent instructions](AGENTS.md) → [task board](plan/BOARD.md) |
| See the interface before building | [Panel, terminals and review flow](docs/UI.md) · [Facade source study](docs/FACADE.md) |
| Understand how it fits together | [Architecture](docs/ARCHITECTURE.md) · [decision record](docs/DECISIONS.md) |
| Check infrastructure and spend | [Local setup and release plan](docs/INFRASTRUCTURE.md) · [privacy and trust](SECURITY.md) |
| Find a protocol, algorithm, test or task | [Documentation index](docs/README.md) |

## Target end-to-end workflow

A developer asks two agents to implement free shipping on orders of $100 or more. Each runs in a different worktree. The cart offers free shipping on a $100 basket with a one-cent coupon. Checkout adds $8. Both components pass their own tests.

Branchraft runs the same basket through both components, asks whether the threshold applies before or after coupons, records the decision, and retests the combined tree. The owner reviews the exact tested change before it moves to a local integration branch. The full shipping fixture is planned for BR-12. The current demo covers local sessions and recovery.

~~~mermaid
flowchart LR
  A[Task and scope] --> B[Route and reserve]
  B --> C[Isolated runs]
  C --> D[Combined candidate]
  D --> E{Checks pass?}
  E -->|No| F[Evidence and decision]
  F -->|Revised attempt| B
  E -->|Yes| G[Review tested commit]
  G --> H[Local integration branch]
~~~

## Product decisions

- Start on macOS in the VS Code sidebar with editor terminals. Rust owns the long-running processes. TypeScript owns the extension and a small webview.
- Build the fake provider first. Add optional local Codex and Claude Code adapters. Existing subscriptions can have quotas. Metered API use stays outside the development path.
- Keep approved decisions and task history per repository in SQLite. The UI shows estimates, actual charges and unknown usage separately.
- No hosted backend, remote push, telemetry or unattended merge into the user's current branch. The first release requires approval. Later local automation is opt-in.

## First instruction to a coding agent

> Read AGENTS.md, CONTEXT.md, HANDOFF.md and plan/BOARD.md. Check the current branch, working tree and completed evidence. Respect open review gates. When implementation is authorized, take the first unblocked task, follow its acceptance checks and leave a precise handoff. Use only offline fixtures. Do not run paid agents.

See [ready-to-use prompts](plan/PROMPTS.md) for handoffs and review. This is an independent design informed by [Facade Code](https://github.com/y5ez3g/facadecode). The design and implementation are original. No upstream code or assets are included.
