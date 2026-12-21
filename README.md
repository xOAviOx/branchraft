# Branchraft

A local VS Code extension for running coding agents side by side, coordinating their edits and checking what their combined work actually does.

**BR-03 is ready for review.** The [terminal runtime](docs/RUNTIME-GUIDE.md) runs a local fixture in real terminals or structured jobs. It supports foreground input, reconnects and process cleanup. The [BR-02 store](https://github.com/xOAviOx/branchraft/tree/work/br-02-store) is on a separate review branch. The daemon, VS Code interface and live providers follow later.

## Run the foundation

Use Rust 1.100.1 and Node 24.24.0. See [setup, pinned tools and cache instructions](docs/FOUNDATION.md) before the first run. From a checkout with warm caches, run the following.

~~~sh
npm ci --offline --ignore-scripts --no-audit --no-fund
npm run check:foundation
npm run --silent fixture -- --serve < fixtures/protocol/requests.jsonl
~~~

The sample retries a task and a launch using the same operation keys. The final snapshot contains one assigned task and one run. Nothing connects to an AI account. [Review evidence](plan/REVIEW-BR-01.md) lists the covered checks and remaining work.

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

Branchraft runs the same basket through both components, asks whether the threshold applies before or after coupons, records the decision, and retests the combined tree. The owner reviews the exact tested change before it moves to a local integration branch. The full shipping fixture is planned for BR-12. The current exercise covers protocol behavior only.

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
