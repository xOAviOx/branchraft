# Handoff · BR-10 routing and attribution

## Next session focus

Run the isolated offline gate on the committed BR-10 integration.

## Context

The owner requested a BR-09 review and push, then [BR-10](plan/COORDINATED-WORK.md#br-10) on a feature branch. Routing owns `work/br-10-routing` from `fc76756` on `work/br-09-memory`. Keep local and GitHub main unchanged. No concurrent writer or inherited edits. The original Mac uses `source ../../work/br-tools/env.sh` in Bash.

## Progress

The [BR-09 review](plan/REVIEW-BR-09.md#br-10-takeover-review) tightened redaction and refreshes affected briefings. The isolated checkout passed 109 Rust tests, one doctest, 14 Node tests and two clean regenerations. The exact reviewed commit was pushed and verified. The new routing library passed four tests covering all three policies, manual pins, comparable history, conservative caps and rate-card arithmetic. At `77ee92c` scoring is complete. The current ledger checkpoint adds three offline replay tests. A quota interruption followed by a different provider’s repair costs 600 synthetic USD micros once the missing receipt arrives. The separate 80 micros of abandoned work never enter that denominator. The ledger is at `795cfcf`. Migration 011 binds the selected profile and prices in the same transaction as the assignment. The CLI can preview, configure, inspect and reconcile. Three scheduler cases, the paired command workflow, durable pricing after restart, shared wire vectors, TypeScript checks and strict Clippy passed. The CLI walkthrough at `f6547b6` showed unknown spend, then 42 after duplicate delivery, then 37 after correction. Both VS Code profiles passed with 28 captures. The isolated run detected `Locked` on immediate handoff restart. A duplicate descriptor reproduced it independently. The writer now explicitly unlocks after SQLite closes. All 22 store tests, a doctest, the original restart case and strict Clippy passed. At `719f7e8` the fresh offline gate passed 123 Rust tests, a doctest and 14 Node tests. The second VS Code run passed with 28 captures. A further [ledger case](tests/routing/ledger.rs) found that concurrent tasks were sampled in start order. The history now orders by finish time with start as the fallback for missing durations. All four ledger cases passed. Confirm the complete corrected build before publishing.
