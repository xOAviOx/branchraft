# Implementation packets · Coordinated work

Use [board](BOARD.md) prerequisites. Scenario IDs refer to [testing](../docs/TESTING.md). New shared interfaces, root dependencies and cross-cutting migrations go through the integrator.

## BR-06

The **Git integration** contributor owns `crates/git/`, `tests/git/`.

Read [Git protocol](../docs/GIT.md) and [data](../docs/DATA.md). Build the synthetic Git repository factory, canonical path checks, scope intersection logic, worktree ownership journal, admission transaction and immutable snapshots. Account for case and Unicode aliases, nested paths, both rename endpoints and dirty/untracked files. Expose safe inspection and a quarantine path. Keep promotion disabled.

**Acceptance**

T06 and preservation cases in T15. Show a same-path race, prefix boundary, scope violation and untouched dirty source checkout. A retained worktree must have a recoverable ownership record.

## BR-07

The **orchestration** contributor owns `crates/orchestrator/`, `crates/mcp/`, `tests/plans/`.

Read [scheduler](../docs/SCHEDULER.md) and [wire](../docs/PROTOCOL.md). Implement approval, DAG validation, deterministic ready selection, atomic reservation, job state transitions, pause, stop, dependency handling and explicit parent limits. Wire the inbox and scoped MCP tools to authorized operations. Use fixed manual profile selection and fixture tasks until routing lands. Disable unknown commands.

**Acceptance**

T07 and T10. A reader or malicious peer cannot act as an owner. Reservation failure leaves no partial lock. Parent cancellation and quota exhaustion preserve evidence. A message appears in a second fixture's inbox exactly once at the application level.

## BR-08

The **provider integration** contributor owns `crates/providers/src/codex/`, `crates/providers/src/claude/`, `fixtures/providers/` and provider adapter tests.

Read [runtime](../docs/RUNTIME.md) and [usage rules](../docs/ROUTING.md). Implement version/capability detection, argv construction, permission-preserving launch profiles, structured parsing, native resume capability checks and normalized token events. Test using executable shims with synthetic records. No real provider invocation in automated tests. Mark unverified versions accordingly.

**Acceptance**

T05 plus usage-ingestion cases of T11. Include error results on exit zero, duplicated and split JSON, unsupported flags, a permission hold and interrupted resumed sessions. No fallback to API-key billing. Distinguish shim results from live compatibility.

## BR-09

The **memory and continuity** contributor owns `crates/policy/src/memory/`, `tests/memory/` and handoff rendering templates.

Read [memory](../docs/MEMORY.md). Implement proposal, human approval, search, scoped retrieval, explicit supersession and dependency invalidation. Produce size-bounded briefings and export previews. Ensure no raw shell history or hidden model state is needed for replacement runs. Coordinate MCP and persistence changes via the respective owners.

**Acceptance**

T12 and T18. Have two fixture providers exchange an approved rule. Change it mid-check. The previous proof becomes stale. A fresh reviewer resumes with a redacted packet and points to the correct pending check.

## BR-10

The **routing and accounting** contributor owns `crates/policy/src/{routing,usage}/`, `fixtures/cost/` and `tests/routing/`.

Read [routing](../docs/ROUTING.md). Add capability filtering, policy weights, budget holds, provider choice explanation, user override and outcome recording. Track partial usage, versioned rates, source references, estimates, currencies, manual reconciliation and retry cost. Return report data to the host. Do not rank incomparable outcomes as universal model quality.

**Acceptance**

T11 with the published numeric example under both Balanced and Quality policies. Show one quota interruption, unknown price with a hard cap, late billing evidence, duplicate delivery, repair by a different provider and an unknown actual total. No double counting.
