# Documentation map

If you are new to this repository, start with the [overview](../README.md) and [portable context](../CONTEXT.md). The [handoff](../HANDOFF.md) is the current checkpoint. The [task board](../plan/BOARD.md) is the source of execution status. Start with [the implemented foundation](FOUNDATION.md) and [local store](STORE.md). The remaining architecture describes staged targets.

The [BR-03 runtime guide](RUNTIME-GUIDE.md) covers the local process harness, terminal limits and [acceptance evidence](../plan/REVIEW-BR-03.md).

The [BR-04 daemon and CLI guide](DAEMON.md) includes the terminal walkthrough, [editor wire examples](../fixtures/protocol/daemon.jsonl), recovery rules and [review evidence](../plan/REVIEW-BR-04.md).

## Read only what your assignment needs

| Area | Design authority | Implementation packets |
| --- | --- | --- |
| User outcome and scope | [Product](PRODUCT.md) · [Decisions](DECISIONS.md) | [Milestones](../plan/BOARD.md) |
| Visual design and behavior | [Pinned Facade study](FACADE.md) · [Sidebar and editor](UI.md) | [BR-05](../plan/FOUNDATION.md#br-05) · [BR-13](../plan/DELIVERY.md#br-13) |
| Runtime topology | [Architecture and ownership](ARCHITECTURE.md) · [Wire and MCP](PROTOCOL.md) | [BR-01](../plan/FOUNDATION.md#br-01) · [BR-04](../plan/FOUNDATION.md#br-04) |
| Data and recovery | [Storage](DATA.md) · [Store guide](STORE.md) · [Security](../SECURITY.md) | [BR-02](../plan/FOUNDATION.md#br-02) |
| Interactive and structured providers | [Runtime](RUNTIME.md) | [BR-03](../plan/FOUNDATION.md#br-03) · [BR-08](../plan/COORDINATED-WORK.md#br-08) |
| Task coordination and write isolation | [Scheduling](SCHEDULER.md) · [Git and integration](GIT.md) | [BR-06](../plan/COORDINATED-WORK.md#br-06) · [BR-07](../plan/COORDINATED-WORK.md#br-07) |
| Cross-provider continuity | [Runtime memory](MEMORY.md) | [BR-09](../plan/COORDINATED-WORK.md#br-09) |
| Cost, model selection and outcomes | [Routing and accounting](ROUTING.md) | [BR-10](../plan/COORDINATED-WORK.md#br-10) |
| Combined verification | [Git gates](GIT.md) · [Counterexample](COUNTEREXAMPLE.md) | [BR-11](../plan/DELIVERY.md#br-11) · [BR-12](../plan/DELIVERY.md#br-12) |
| Safe delivery | [Local infrastructure](INFRASTRUCTURE.md) · [Acceptance matrix](TESTING.md) · [Security](../SECURITY.md) | [BR-14](../plan/DELIVERY.md#br-14) · [BR-15](../plan/DELIVERY.md#br-15) |

## Contributor context

Use [AGENTS.md](../AGENTS.md) as the shared instruction source. The [Claude Code](../CLAUDE.md), [Gemini](../GEMINI.md) and [Copilot](../.github/copilot-instructions.md) files point back to it. Contributors can work sequentially or follow [coordination rules](../plan/COORDINATION.md). Use [checkpoint format](../plan/CHECKPOINT.md) for an interruption and [prompts](../plan/PROMPTS.md) to restart.

## Updating the plan

A behavior change belongs in its design authority, the related acceptance case and its task packet. Record a decision when the change affects an architectural boundary. Keep current progress out of the permanent context brief. Review examples and anchors after modifying titles. Never represent a future target as a working command until there is implementation evidence.
