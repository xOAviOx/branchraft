# Handoff · BR-07 orchestration

## Next session focus

Verify the [BR-07 packet](plan/COORDINATED-WORK.md#br-07) with the clean offline build, then document the final evidence.

## Context

The owner requested BR-06 review and fixes, followed by BR-07 on `work/br-07-orchestration`, starting at `1fa1143`. Push only this feature branch after the offline checks. Leave local and GitHub main unchanged. Orchestration owns the new scheduler, MCP bridge, fixtures, store and daemon integration and shared documentation.

## Progress

BR-06 passed 16 original Git cases. Bugbot identified hidden edits, nested checkout roots and changed observations on replay. The fixes passed 19 Git tests, 17 store tests and one doctest. See [review](plan/REVIEW-BR-06.md). The fixes landed at `17eb228`. Migration 008 and generated v1 types passed 19 Git, 17 store and five wire tests plus the store doctest. At `3a05714` the durable journal was in place. The CLI, daemon and MCP bridge then ran a disposable two-task shipping walkthrough, including a message and two private snapshots. At `aca1525` the daemon and CLI were connected. All 13 IPC cases and ten coordination cases passed in direct runs, including the 21-second lost heartbeat exercise and a two-parent Git base. The first clean check at `a837d74` passed the Rust cases and stopped because AJV lacked the new unsigned formats. The corrected decoder and shared plan vectors passed the five Rust codec tests and nine Node tests. Rerun the full gate and host. On the original Mac load pinned tools in Bash with `source ../../work/br-tools/env.sh`.

## Boundaries

Fixture-only, zero paid calls. Keep unknown writers held. No promotion, merge or live provider. Read the [scheduler](docs/SCHEDULER.md) and [protocol](docs/PROTOCOL.md) before changing approvals or grants.
