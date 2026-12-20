# Branchraft

A local VS Code extension for running coding agents side by side, coordinating their edits and checking what their combined work actually does.

**Planning repository · No application code yet.** This edition is the implementation brief. It includes a source study, technical contracts, interface specifications, acceptance scenarios and a resumable work queue. No model account, paid service or cloud environment is needed to read or implement the offline path.

## Start here

| If you want to… | Open |
| --- | --- |
| Give another AI the project in one file | [Portable project context](CONTEXT.md) |
| Continue from the previous session | [Handoff](HANDOFF.md) → [agent instructions](AGENTS.md) → [task board](plan/BOARD.md) |
| See the interface before building | [Panel, terminals and review flow](docs/UI.md) · [Facade source study](docs/FACADE.md) |
| Understand how it fits together | [Architecture](docs/ARCHITECTURE.md) · [decision record](docs/DECISIONS.md) |
| Check infrastructure and spend | [Local setup and release plan](docs/INFRASTRUCTURE.md) · [privacy and trust](SECURITY.md) |
| Find a protocol, algorithm, test or task | [Documentation index](docs/README.md) |

## One workflow to build first

A developer asks two agents to implement free shipping on orders of $100 or more. Each runs in a different worktree. The cart offers free shipping on a $100 basket with a one-cent coupon. Checkout adds $8. Both components pass their own tests.

Branchraft runs the same basket through both components, asks whether the threshold applies before or after coupons, records the decision, and retests the combined tree. The owner reviews the exact tested change before it moves to a local integration branch. A deterministic fixture exercises the whole flow without calling a model.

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

> Read AGENTS.md, CONTEXT.md, HANDOFF.md and plan/BOARD.md. Check the current branch, working tree and completed evidence. If implementation is authorized, take the first unblocked task, follow its acceptance checks and leave a precise handoff. Use only offline fixtures. Do not run paid agents.

See [ready-to-use prompts](plan/PROMPTS.md) for handoffs and review. This is an independent design informed by [Facade Code](https://github.com/y5ez3g/facadecode). The repository contains original planning documents. No upstream code or assets are included.
