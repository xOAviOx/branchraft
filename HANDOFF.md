# Handoff · BR-10 routing and attribution

## Next session focus

Connect the [T11 scoring example](docs/ROUTING.md) to attempt accounting and the durable scheduler.

## Context

The owner requested a BR-09 review and push, then [BR-10](plan/COORDINATED-WORK.md#br-10) on a feature branch. Routing owns `work/br-10-routing` from `fc76756` on `work/br-09-memory`. Keep local and GitHub main unchanged. No concurrent writer or inherited edits. The original Mac uses `source ../../work/br-tools/env.sh` in Bash.

## Progress

The [BR-09 review](plan/REVIEW-BR-09.md#br-10-takeover-review) tightened redaction and refreshes affected briefings. The isolated checkout passed 109 Rust tests, one doctest, 14 Node tests and two clean regenerations. The exact reviewed commit was pushed and verified. The new routing library passed four tests covering all three policies, manual pins, comparable history, conservative caps and rate-card arithmetic.
