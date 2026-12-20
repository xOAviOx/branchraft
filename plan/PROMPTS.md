# Prompts for another AI assistant

Give the assistant access to the private repository or a source archive of the current branch. If it only accepts text, start with [CONTEXT.md](../CONTEXT.md) and [HANDOFF.md](../HANDOFF.md), then the board, task packet and linked specs. These prompts work without special commands or plugins.

## Review the plan without building

> Read README.md, CONTEXT.md, AGENTS.md, HANDOFF.md and plan/BOARD.md. Review the architecture for failure cases, cost assumptions, UX fidelity and contract inconsistencies. Cite file paths, suggest corrections and explain their trade-offs. Do not implement or install anything.

## Review the first implementation

> Review BR-01 on work/br-01-foundation against 0283e42. Read AGENTS.md, CONTEXT.md, HANDOFF.md, plan/BOARD.md and plan/REVIEW-BR-01.md. Verify the BR-01 scope in plan/FOUNDATION.md, reproduce the offline gate and review negative cases. Report concrete findings with paths. Leave main unchanged. Do not launch live providers.

## Resume after a usage limit

> You are taking over Branchraft from a different assistant. Read the four entry files AGENTS.md, CONTEXT.md, HANDOFF.md and plan/BOARD.md. Find the in-progress task and any worker checkpoint. Compare the recorded branch, base, commits and pending paths to the actual worktree. Preserve existing work and establish ownership before writing. Reproduce the last focused check. Continue only the authorized task. Report what was inherited, what changed, and what still needs verification. Update the checkpoint so the next assistant can start without this conversation.

## Assign one worker

> Take task [ID] on branch [BRANCH] at [BASE]. Read the linked packet and acceptance scenarios. Your write scope is [PATHS]. The integrator owns common files and the board. Request boundary changes through the integrator. Use deterministic offline fixtures. Provide a reviewable diff, command results, limitations and a worker checkpoint. Do not merge, push or launch other agents without authorization.

## Independent review

> Review [TASK] from [BASE] through [HEAD] against its task packet, security rules and test IDs. Check negative paths, data loss, mistaken approval, accidental charges, privacy and backward compatibility. Reproduce failures locally with fixtures. Report findings in severity order with paths and proof. State what remains untested. Do not rewrite the implementation during review.
