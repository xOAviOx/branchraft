# Prompts for another AI assistant

Give the assistant access to the private repository or the Markdown archive. If it only accepts text, start with [CONTEXT.md](../CONTEXT.md) and [HANDOFF.md](../HANDOFF.md), then the board, task packet and linked specs. These prompts work without special commands or plugins.

## Review the plan without building

> Read README.md, CONTEXT.md, AGENTS.md, HANDOFF.md and plan/BOARD.md. Review the architecture for failure cases, cost assumptions, UX fidelity and contract inconsistencies. Cite file paths, suggest corrections and explain their trade-offs. Do not implement or install anything.

## Start the first build when authorized

> Build BR-01 only. Read AGENTS.md, CONTEXT.md, HANDOFF.md, plan/BOARD.md and the BR-01 section in plan/FOUNDATION.md. Inspect Git and tool availability first. Use the offline fixture path and zero paid services. Implement the smallest complete contract and test scaffold, run its acceptance checks, record exact evidence and leave a checkpoint. Do not launch live model providers or deploy.

## Resume after a usage limit

> You are taking over Branchraft from a different assistant. Read the four entry files AGENTS.md, CONTEXT.md, HANDOFF.md and plan/BOARD.md. Find the in-progress task and any worker checkpoint. Compare the recorded branch, base, commits and pending paths to the actual worktree. Preserve existing work and establish ownership before writing. Reproduce the last focused check. Continue only the authorized task. Report what was inherited, what changed, and what still needs verification. Update the checkpoint so the next assistant can start without this conversation.

## Assign one worker

> Take task [ID] on branch [BRANCH] at [BASE]. Read the linked packet and acceptance scenarios. Your write scope is [PATHS]. The integrator owns common files and the board. Request boundary changes through the integrator. Use deterministic offline fixtures. Provide a reviewable diff, command results, limitations and a worker checkpoint. Do not merge, push or launch other agents without authorization.

## Independent review

> Review [TASK] from [BASE] through [HEAD] against its task packet, security rules and test IDs. Check negative paths, data loss, mistaken approval, accidental charges, privacy and backward compatibility. Reproduce failures locally with fixtures. Report findings in severity order with paths and proof. State what remains untested. Do not rewrite the implementation during review.
