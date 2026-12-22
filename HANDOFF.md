# Handoff · BR-08 provider integration

## Next session focus

Repeat the offline checkout after updating the board and preserving the measured prefix on bad input. Use the [runtime](docs/RUNTIME.md) and [cost contract](docs/ROUTING.md).

## Context

The owner asked to continue from `80da29f` on `work/br-07-orchestration`. Provider integration owns `work/br-08-providers`. Keep both main branches unchanged and check the feature branch offline before publishing. The original Mac uses `source ../../work/br-tools/env.sh` in Bash.

## Progress

The tree was clean. All ten inherited scheduler cases passed. The BR-07 acceptance review found early inbox delivery receipts. The corrected delivery order passed 11 coordination tests and 13 daemon IPC tests. See [BR-07 evidence](plan/REVIEW-BR-07.md). After `5ba3bcc` the managed stdin and normalized counter changes passed 19 domain, runtime and fixture tests. From `bd12b4c`, migration 009 and the read-only usage command passed 18 store tests, one doctest and the IPC restart check. From `d04a3ce` the new adapter tests passed all nine cases and strict workspace Clippy passed. The interruption case now keeps partial usage separately from final session totals.

At `f1534b6` all 95 Rust tests and one doctest passed in isolation. The documentation check caught BR-11 still marked Waiting after BR-07 completion. Its prerequisites are met. The first editor pass closed during the viewport checks. Repeat with a fresh profile.

## Limits

No real CLI invocations, credentials, paid inference, promotion or changes to the editor workflow. Use only local executable shims. Keep live compatibility explicitly unverified.
