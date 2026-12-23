# Handoff · BR-10 routing and attribution

## Next session focus

Bind [T11](docs/ROUTING.md) decisions and manual evidence to the SQLite planning transaction.

## Context

The owner requested a BR-09 review and push, then [BR-10](plan/COORDINATED-WORK.md#br-10) on a feature branch. Routing owns `work/br-10-routing` from `fc76756` on `work/br-09-memory`. Keep local and GitHub main unchanged. No concurrent writer or inherited edits. The original Mac uses `source ../../work/br-tools/env.sh` in Bash.

## Progress

The [BR-09 review](plan/REVIEW-BR-09.md#br-10-takeover-review) tightened redaction and refreshes affected briefings. The isolated checkout passed 109 Rust tests, one doctest, 14 Node tests and two clean regenerations. The exact reviewed commit was pushed and verified. The new routing library passed four tests covering all three policies, manual pins, comparable history, conservative caps and rate-card arithmetic. At `77ee92c` scoring is complete. The current ledger checkpoint adds three offline replay tests. A quota interruption followed by a different provider’s repair costs 600 synthetic USD micros once the missing receipt arrives. The separate 80 micros of abandoned work never enter that denominator. Store and host integration remain pending.
