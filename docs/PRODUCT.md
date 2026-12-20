# Product scope and release promises

Branchraft is for a developer who already uses CLI coding agents and wants parallel work without losing control of edits, correctness or spend. Every feature must be usable from the agent list, command palette or the selected terminal.

## End-to-end behavior

1. Open a trusted local Git workspace. In an empty sidebar choose **New agent**. The bundled fixture is ready. An unavailable CLI explains how to enable it without requesting a key.
2. Choose an interactive terminal or a managed task. A managed task includes an outcome, acceptance checks, allowed paths, capability needs, effort class and limits. One brief may produce a proposed list of dependent tasks. Review the list before dispatch.
3. See who will do each task, exclusions, known cost basis and any file contention. Amend scope or model before launch. Use a manual assignment or a deterministic policy.
4. Work from the editor. Pin, rename, filter, inspect, send a message, stop or reattach. A task waiting on another agent says why. An agent cannot silently delegate an unlimited fan-out.
5. When a change is ready, review the diff, changed paths, isolated results and combined results. A disagreement opens a concrete example. Approving a rule and approving a merge are separate decisions.
6. Accept a tested local integration commit. Return to the task detail to see all attempts, time, outcome and billing evidence. Export a redacted handoff to another assistant.

## Delivery boundaries

| Stage | Exit demonstration | Deliberate limits |
| --- | --- | --- |
| Walking skeleton | Start and reattach two fixture terminals, close one tab and see the run continue. Receive one directed message. | No credentials or real model. |
| Local alpha | Execute a scoped job on a disposable repository. Hold an overlapping job. Freeze a diff, run checks, show evidence, approve a local promotion. | Manual routing and human approval. |
| Feature complete beta | Model selection, provider adapters, durable decisions, delegation, accounting and the 42-cart workflow work together in local fixtures. | No cross-machine services or marketplace account. |
| Release candidate | Repeatable offline build from a warm cache, recovery drills, accessible key flows and opt-in low-risk automation. | No claim of live compatibility without a separately recorded live smoke test. |

## Success measures

- From an installed extension and ready fixture, reach a working terminal using the keyboard without leaving VS Code. Duplicate launch requests create one run.
- With two concurrent workers, a conflicting claim is held before the second writer starts. Out-of-scope changes cannot enter a candidate. A missing check cannot pass.
- A fresh provider receives a relevant accepted rule with provenance. Another repository receives nothing. No raw transcript is required for handoff.
- A reviewer can reproduce every blocking decision from a stored input, version, expected result and observed output. Missing usage is visible and excluded from numeric totals with coverage reported.
- No test or recorded demo requires an inference call, remote Git operation or cloud resource. Measure against [acceptance scenarios](TESTING.md).

## Explicit non-goals

No standalone desktop shell, general-purpose cloud scheduler, autonomous production deployment, shared hosted team account or promise of universal semantic conflict detection. A packaged application, model benchmark or actual version support claim needs implementation evidence. The existing plan alone does not establish any of them.
