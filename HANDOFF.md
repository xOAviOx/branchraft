# Handoff · BR-09 shared memory

## Next session focus

Implement the [memory contract](docs/MEMORY.md) on the existing planning fixture. Run the clean offline and editor walkthroughs and record the review evidence.

## Context

The owner requested review and push of BR-08 and development on a BR-09 feature branch. Both main branches must stay unchanged. The clean base is `cf37a76` on `work/br-08-providers`. Memory owns `work/br-09-memory`. No other writer is active.

## Progress

The [BR-08 correction](plan/REVIEW-BR-08.md#br-09-takeover-review) passed all 96 Rust tests, one doctest, 14 Node tests and two clean protocol regenerations in a network-denied checkout. The reviewed branch was pushed and verified. The new policy crate passed three offline tests for scoping, required pages and redacted previews. After `c4f4126` migration 010 and dependency invalidation passed all 19 storage tests and one fixture doctest. The schema 1 backup check initially failed on the new metadata column and now reads the original schema. After `0855c87` all four cross-provider memory cases, the paired CLI and stdio bridge integration, five Rust codec tests and nine Node tests passed. After `c0e8d54` all five memory integration cases passed including expiry. Twenty store tests including schema 9 upgrade, three policy tests, one doctest, strict Clippy and the CLI/MCP test passed. The original Mac can use `source ../../work/br-tools/env.sh` in Bash. Run only executable shims. See [BR-09](plan/COORDINATED-WORK.md#br-09) for T12 and T18.
