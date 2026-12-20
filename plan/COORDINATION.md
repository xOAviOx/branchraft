# Coordination between coding assistants

## One writer per assignment

The owner can build sequentially with one assistant. Parallel work is optional. When explicitly using multiple workers, designate a single integrator for the current milestone. The integrator owns shared planning files, root build files, generated contracts, migration order and final integration. Each worker owns its task's listed paths. Agree any overlap before editing.

1. Fetch the current repository state when connected. Review [the board](BOARD.md), recent commits and pending changes. Start from the agreed base. Use a separate branch and worktree for each concurrent contributor.
2. The integrator records task ID, role, branch, base revision and scope in the board or a linked checkpoint before assignment. One worker per task. Branch pattern `work/br-03-runtime`. The board records assignments. It cannot lock files. If claims race, stop duplicate work and reconcile.
3. Leave shared dependencies to the integrator. Send an interface proposal with the old and new contract, compatibility, fixture, affected tests and consumers. Do not resolve a conflict by regenerating another worker's output blindly.
4. At review, the worker supplies a small diff, boundary changes, focused checks, limitations and [checkpoint](CHECKPOINT.md). An independent reviewer inspects evidence and negative cases. The integrator runs the combined relevant checks on the exact integration tree.
5. Mark Done only with reviewed evidence, merged work and no unresolved required check. Recompute readiness. Update [HANDOFF.md](../HANDOFF.md) to point at the next task.

## When a provider stops unexpectedly

First inspect `git status --short --branch`, `git worktree list`, `git log -5 --oneline`, `git diff --stat` and `git diff --cached --stat`. Include untracked paths in the inventory. Compare them with the latest checkpoint and exactly one task's write set.

Confirm no earlier writer is active before taking ownership. Preserve dirty edits and ask the integrator to resolve ambiguous ownership. Never use a hard reset or delete an unfamiliar worktree. If a clean checkpoint commit exists, branch from it and reproduce the last focused check. Otherwise review and preserve the existing diff first. A verbal claim of success without evidence is pending.

For a provider with only chat access, share [portable context](../CONTEXT.md), [handoff](../HANDOFF.md), the exact task packet, relevant specs and a sanitized diff. The private URL by itself does not grant access. Use [the prompts](PROMPTS.md). Do not export unrelated repository contents or grant account access automatically.
