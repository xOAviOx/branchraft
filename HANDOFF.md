# Handoff · BR-07 orchestration

## Next session focus

Exercise the [BR-07 packet](plan/COORDINATED-WORK.md#br-07) with dedicated scheduling, cancellation and MCP regression tests.

## Context

The owner requested BR-06 review and fixes, followed by BR-07 on `work/br-07-orchestration`, starting at `1fa1143`. Push only this feature branch after the offline checks. Leave local and GitHub main unchanged. Orchestration owns the new scheduler, MCP bridge, fixtures, store and daemon integration and shared documentation.

## Progress

BR-06 passed 16 original Git cases. Bugbot identified hidden edits, nested checkout roots and changed observations on replay. The fixes passed 19 Git tests, 17 store tests and one doctest. See [review](plan/REVIEW-BR-06.md). The fixes landed at `17eb228`. Migration 008 and generated v1 types passed 19 Git, 17 store and five wire tests plus the store doctest. At `3a05714` the durable journal was in place. The CLI, daemon and MCP bridge then ran a disposable two-task shipping walkthrough, including a message and two private snapshots. Run the clean offline check before publishing. On the original Mac load pinned tools in Bash with `source ../../work/br-tools/env.sh`.

## Boundaries

Fixture-only, zero paid calls. Keep unknown writers held. No promotion, merge or live provider. Read the [scheduler](docs/SCHEDULER.md) and [protocol](docs/PROTOCOL.md) before changing approvals or grants.
