# Instructions for agents building Branchraft

These apply to contributors working **on Branchraft**. Runtime agents working on someone else's repository use a separate, scoped task brief. Respect the owner's current request and the scope of the current session.

## Start every session

1. Read [CONTEXT.md](CONTEXT.md), [HANDOFF.md](HANDOFF.md) and [plan/BOARD.md](plan/BOARD.md). Run `git status --short --branch`, `git log -5 --oneline` and `git worktree list`. Do not assume the previous agent committed its edits. Preserve unrelated work.
2. Identify planning, implementation or review scope. A planning request does not authorize building software. When asked to build, select the first ready task whose prerequisites are proven, or the task the owner specifies. Read its linked acceptance scenarios and module spec only.
3. Check [architecture](docs/ARCHITECTURE.md), [decisions](docs/DECISIONS.md) and the relevant wire or data contract before changing public boundaries. Resolve differences against the newest owner direction, tested behavior and accepted decisions. Record any change of contract and migrate its consumers together.
4. If multiple contributors are active, follow [coordination](plan/COORDINATION.md). Claim a bounded write set. One integrator updates shared planning files. Never assume another agent is running, stopped or available.

## Implementation guardrails

- Local, fixture-first and zero incremental spend. No paid service, API key, hosted runner or telemetry required to build, test or demonstrate. Never launch another live agent as part of tests. User-requested live trials are separate and optional.
- VS Code sidebar and native editor terminals first. Use public APIs, an original identity and theme variables. No copied upstream files, private VS Code internals, external fonts or remote assets.
- Put behavior in the daemon. Treat prompts, model output, worktrees and webview messages as untrusted input. Never bypass CLI permission or trust checks. Apply [security rules](SECURITY.md).
- Keep owned worktrees separate. No automated pushes, customer-branch rewrites, destructive cleanup of unknown files or implicit promotion. A command exit or model's “done” message cannot approve changes.
- Keep code changes scoped and reversible. On dependency additions, document purpose, license, offline test path and alternative. Lock resolved versions. Version wire and stored data changes explicitly.
- The paths and commands described for future code are targets. Do not claim they exist before scaffolding. Never invent test results. Run affected checks from [testing](docs/TESTING.md) and include exact outcomes or blockers.

## Before stopping or hitting a limit

Checkpoint after each meaningful change, before context compression or switching providers. Save a short update using [the template](plan/CHECKPOINT.md). Record task, branch, last known commit, pending paths, tests, remaining uncertainty and exactly one next action. The integrator updates [HANDOFF.md](HANDOFF.md) and [board](plan/BOARD.md). Keep stable decisions in the specs. Never put secrets, private prompts, absolute user paths or raw logs in Git.

If a handoff is incomplete, recover from the tree, tests and task acceptance criteria. Do not discard edits, release another worker's claim, or mark a task done based only on a summary.
