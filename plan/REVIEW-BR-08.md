# BR-08 · Provider and usage evidence

[BR-08](COORDINATED-WORK.md#br-08) is ready for acceptance review on `work/br-08-providers`. The branch starts from `80da29f` on `work/br-07-orchestration`. It includes [the BR-07 inbox correction](REVIEW-BR-07.md#br-08-takeover-review) at `5ba3bcc`. These are local implementation checks. No live provider version has been certified.

## Reproduce the checks

The verified implementation is `bbbaaf4` on 2026-12-22, macOS arm64 with Apple Git 2.39.5, Rust 1.100.1, Node 24.24.0 and warm caches. Follow the [provider walkthrough](../docs/PROVIDERS.md) for both demos.

- `bash scripts/check-offline-macos.sh` passed in a fresh clone with networking denied except disposable test Unix sockets. Formatting, strict Clippy, 96 Rust tests, one doctest, TypeScript checks, 14 Node tests, fixture replay, documentation checks, editor build and two clean schema regenerations passed.
- `npm run test:host` passed with fresh restricted and trusted VS Code 1.149.0 profiles. The walkthrough captured 28 images, checked three themes at three widths in both densities, detached and stopped workers, then recovered three records without a duplicate launch. Reload used test-only in-memory SecretStorage. Production Keychain persistence remains unverified.
- `cargo run --locked --offline -p branchraft-providers --example provider_replay` reproduced the synthetic totals. The daemon CLI separately returned one fixture record with eight input and three output tokens and an unknown estimate before and after restart.

## Acceptance coverage

| Scenario | Evidence |
| --- | --- |
| T05 · [Profiles](../crates/providers/src/profile.rs) | The [adapter tests](../crates/providers/tests/adapters.rs) check whole flags, unverified help, a substituted executable, a symlink, prompt size, launch arguments and the synthetic version. A fresh PTY has no prompt arguments. Only the checked-in shim is used for managed execution. |
| T05 · Stream and process state | Split JSON and identical final lines produce a single result. Malformed data, unfinished lines, conflicting reports, a missing result, a nonzero exit after apparent success and structured errors on exit zero all fail to report success. Permission, authentication and quota events hold the run. Private message text is absent from normalized history. |
| T05 · Native resume | A closed predecessor must match the provider and project. The run ID changes, the provider session is explicit and mismatches fail. An interrupted predecessor supplies no cumulative baseline. Interrupting the resumed job preserves one latest assistant count without inventing a price. |
| T11 · [Usage ingestion](../crates/domain/src/meter.rs) | Input includes cache reads and writes. Reasoning is part of output. Integer counters above JavaScript’s safe range and decimal micro-USD rounding are tested. The second Claude session reading allocates 8 input, 3 output and an estimate of 7,656 micro-USD to the resumed attempt. |
| T11 · [Store](../crates/store/src/tests.rs) and [IPC](../tests/ipc/daemon.rs) | Duplicate events do not increase the total. Conflicting IDs and decreasing snapshots roll back, stale generations fail, and restart preserves the measured allocation. A failed job can report partial usage. No charge is created. [Shared frames](../fixtures/protocol/measured.jsonl) cover explicit zero and unknown values in both codecs. |

## Findings and limits

The first isolated run stopped at the board check because BR-11 was still waiting after its prerequisites passed. The board now marks it ready. A new regression test exposed dropped counts when a malformed line followed a valid assistant response. The runtime now keeps the valid prefix and rejects the rest. The first host run lost its window in the light theme checks. A fresh full run passed. An immediate manual read during shutdown failed. Waiting for the previous socket to close allowed the stored result to be read unchanged.

The VS Code workflow and daemon continue to launch the built-in fixture. The two synthetic profiles live in the provider library. An abrupt daemon crash before exit accounting can leave a missing observation. There is no restart of native provider sessions, automatic provider selection, paid inference or billing reconciliation. [BR-10](COORDINATED-WORK.md#br-10) covers the remaining T11 cases. [Decision D14](../docs/DECISIONS.md) describes the boundary.

## BR-09 takeover review

Reviewed `9ececc8` against T05 and T11. Ten adapter cases and the synthetic replay passed. The store could accept a decreasing cumulative estimate or token count after an intermediate reading omitted that field. A failing regression reproduced this with a 750 micro-USD reading, an unknown estimate and then 600 micro-USD. The [meter](../crates/domain/src/meter.rs) now validates each series against its own last observation without replacing unknown values in the allocation. The [store tests](../crates/store/src/tests.rs) cover both gaps and atomic rollback. All 29 provider and store tests and one doctest passed after the correction. The synthetic-only boundaries above still apply.
