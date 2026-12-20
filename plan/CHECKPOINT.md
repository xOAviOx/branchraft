# Portable checkpoint template

The integration owner keeps [HANDOFF.md](../HANDOFF.md) current. A worker operating in parallel can save a separate `plan/checkpoints/BR-XX.md` on their branch. Update after important tests, before switching tools or approaching a quota, and before leaving work unfinished. A committed file cannot contain its own future commit ID. Write the last verified implementation commit, then let the next reader resolve HEAD.

Copy the following into the checkpoint and replace every placeholder.

~~~markdown
# Handoff · <task and short outcome>

## Next session focus
<One concrete next action and the smallest command or observation that would prove progress.>

## Context
- Task ID and links to packet and relevant spec
- Branch, agreed base OID, last verified commit, actor and write scope
- Intended user outcome, approved constraints and open decision

## Progress
- Completed changes and relative file paths
- Pending staged, unstaged and untracked changes, including anything inherited
- Commands actually run, results, failure evidence and checks still unrun

## Decisions
- New decision and link to its rationale
- Interface, storage or migration impact

## Open tasks
1. <Next action>
2. <Required verification and reviewer>

## Blockers
- <Exact limitation, safe recovery and whether another writer is still active>

## Artifacts
- <Relative paths or authorized private links, fixture seed and reproducible evidence>
~~~

Remove unused sections. Never include tokens, environment dumps, raw terminal history, private account identifiers, hidden reasoning or secrets. State explicitly when no implementation or test was run. Keep it readable in under two minutes.
