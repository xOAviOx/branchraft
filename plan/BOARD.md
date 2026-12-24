# Implementation board

**Implementation started.** Ready means prerequisites are satisfied. It does not mean work has started. The current task instructions live in [AGENTS.md](../AGENTS.md). Use [coordination](COORDINATION.md) for claiming and [the test matrix](../docs/TESTING.md) for evidence.

| Task | Deliverable | Needs | State | Owner | Evidence |
| --- | --- | --- | --- | --- | --- |
| [BR-01](FOUNDATION.md#br-01) | Offline workspace and contracts | — | Done | Foundation | [PR #1](https://github.com/xOAviOx/branchraft/pull/1) · [Checks](REVIEW-BR-01.md) |
| [BR-02](FOUNDATION.md#br-02) | Local store and journal | BR-01 | Done | Persistence | [Integrated](REVIEW-BR-02.md) |
| [BR-03](FOUNDATION.md#br-03) | Fixture CLI, jobs and PTYs | BR-01 | Done | Runtime | [Checks and limitations](REVIEW-BR-03.md) |
| [BR-04](FOUNDATION.md#br-04) | Daemon, authenticated transport and CLI | BR-02, BR-03 | Done | Integrator | [Checks and limitations](REVIEW-BR-04.md) |
| [BR-05](FOUNDATION.md#br-05) | VS Code panel and editor terminals | BR-04 | Done | Editor | [Checks and limitations](REVIEW-BR-05.md) |
| [BR-06](COORDINATED-WORK.md#br-06) | Worktrees, path claims and snapshots | BR-02 | Done | Git integration | [Checks and limitations](REVIEW-BR-06.md) |
| [BR-07](COORDINATED-WORK.md#br-07) | Plans, task queue and scoped MCP | BR-04, BR-06 | Done | Orchestration | [Checks and limitations](REVIEW-BR-07.md) |
| [BR-08](COORDINATED-WORK.md#br-08) | Provider adapters and usage ingestion | BR-03, BR-04 | Done | Provider integration | [Checks and limitations](REVIEW-BR-08.md) |
| [BR-09](COORDINATED-WORK.md#br-09) | Accepted memory and handoff export | BR-07 | Done | Memory | [Checks and limitations](REVIEW-BR-09.md) |
| [BR-10](COORDINATED-WORK.md#br-10) | Explainable routing and usage reports | BR-07, BR-08 | Done | Routing | [Checks and limitations](REVIEW-BR-10.md) |
| [BR-11](DELIVERY.md#br-11) | Verification and manual promotion | BR-06, BR-07 | Done | Delivery | [Checks and recovery](REVIEW-DELIVERY.md#br-11) |
| [BR-12](DELIVERY.md#br-12) | Counterexample probes and decision flow | BR-09, BR-11 | Done | Checks | [Probe evidence](REVIEW-DELIVERY.md#br-12) |
| [BR-13](DELIVERY.md#br-13) | Integrated extension and offline walkthrough | BR-05, BR-10, BR-12 | Done | Editor | [Integrated journey](REVIEW-DELIVERY.md#br-13) |
| [BR-14](DELIVERY.md#br-14) | Controlled repairs and opt-in local automation | BR-13 | Done | Delivery | [Bounded automation](REVIEW-DELIVERY.md#br-14) |
| [BR-15](DELIVERY.md#br-15) | Recovery, hardening and local VSIX | BR-14 | Done | Release | [Local VSIX](REVIEW-DELIVERY.md#br-15) |

BR-02 and BR-03 are integrated on this feature branch per owner request. Their original review records remain available. BR-04 was reviewed at `6bb40a5`; its four integration follow-ups are resolved inside BR-05. The BR-05 rerun passed at `2e6dfb2`. BR-06 review fixes are included in the BR-07 feature branch. BR-07 acceptance review and the inbox fix are recorded on the BR-08 feature branch. BR-08 review corrected cumulative counter gaps in `cf37a76` on the provider branch. BR-09 review tightened handoff redaction at `fc76756`. BR-10 builds from that reviewed tip and includes a restart regression. The owner requested that GitHub main stay unchanged.

The [parallel delivery review](REVIEW-DELIVERY.md) completes the planned offline fixture milestones. Live provider compatibility and arbitrary repository execution remain outside this release. The combined feature branch preserves both main refs.

## How to update

The integrator changes the board. Use Waiting → Ready → Active → Review → Done. Use Blocked with a short reason when action is needed. Owner is a role or short handle, never an access token. Evidence links to a commit, test summary and open limitations. A dependency must be Done or have an explicitly agreed versioned stub with its own tests before dependent work can integrate.

The first parallel opportunity is BR-02 and BR-03. After the daemon contract stabilizes, the panel and provider adapters have distinct owners. Only one person or agent edits shared contracts at a time. The board shows dependency order, not permission to start hidden agents.

## Milestones

- Walking skeleton requires BR-01 through BR-05 plus the fixture message path in BR-07.
- Local alpha requires the skeleton, BR-06, BR-07 and BR-11.
- Feature-complete beta requires BR-01 through BR-13.
- Release candidate requires all 15 tasks and the applicable [acceptance evidence](../docs/TESTING.md).
