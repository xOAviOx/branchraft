# Handoff · BR-08 acceptance review

## Next session focus

Start [BR-09](plan/COORDINATED-WORK.md#br-09) from the reviewed provider branch. Read the [memory contract](docs/MEMORY.md) and inspect the existing facts, run context and candidate tables.

## Context

- The integration branch is `work/br-08-providers` from `80da29f` on `work/br-07-orchestration`. The published base `9ececc8` passed the adapter replay. The review fix in the domain meter and store regression tests passed 29 tests and one doctest. Recheck the committed tree offline before pushing. Resolve the final commit with `git rev-parse HEAD`. The provider integrator inherited a clean tree and left no pending implementation edits.
- Keep local and GitHub main unchanged. Use [warm caches](docs/FOUNDATION.md). The original Mac can run `source ../../work/br-tools/env.sh` in Bash. No live providers, credentials or paid calls are needed.

## Progress

- [BR-07 review](plan/REVIEW-BR-07.md#br-08-takeover-review) corrected inbox delivery at `5ba3bcc`. A recipient must retrieve a complete verified page before acknowledging it.
- The [provider walkthrough](docs/PROVIDERS.md) covers argument and capability checks, bounded stdin, structured output, interrupted sessions and usage. The daemon and editor continue to launch only the built-in fixture.
- [Decision D14](docs/DECISIONS.md) and [migration 009](crates/store/migrations/009_measurements.sql) cover per-attempt counters, cumulative baselines and estimates. `branchraft usage RUN GENERATION` reads the paired daemon’s stored facts over [v1](docs/PROTOCOL.md). A crash before exit accounting can lose measurements. Estimates never create charges.

## Verification

`bash scripts/check-offline-macos.sh` passed on the implementation with 96 Rust tests, one doctest, 14 Node tests and two clean regenerations. The initial board failure was corrected. `npm run test:host` passed on a fresh profile after an earlier window closed. See [the review record](plan/REVIEW-BR-08.md) for limitations and reproduction. Live CLI compatibility and production Keychain reload remain unverified.

## Board

[BR-09](plan/COORDINATED-WORK.md#br-09) is the next ready packet in sequence. Its scope is approved project memory and redacted handoff export. BR-11 also has its prerequisites. BR-10 is ready after the BR-08 review. No second writer is active.
