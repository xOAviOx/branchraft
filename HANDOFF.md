# Handoff · BR-03 ready for review

## Next session focus

Review [BR-03](plan/REVIEW-BR-03.md) independently with `git diff 17108cf...HEAD -- crates/runtime crates/providers fixtures/cli`. Check the T04 and synthetic T05 evidence against [the packet](plan/FOUNDATION.md#br-03).

## Context

- The owner requested BR-03 and authorized pushing `work/br-03-runtime` after offline checks. Base `17108cf` is the merged BR-01 tree. The runtime role owns the two new crates, fixture executable, workspace registration and continuity docs.
- Last verified implementation commit `7418903`. Resolve HEAD for the documentation checkpoint. There were no inherited edits and no implementation files remain pending. At takeover inspect `git status --short --branch`, upstream main and the [board](plan/BOARD.md). No other local writer is known.
- [BR-02](https://github.com/xOAviOx/branchraft/tree/work/br-02-store) was still separate at `916fdcb`. Its [handoff](https://github.com/xOAviOx/branchraft/blob/work/br-02-store/HANDOFF.md) remains authoritative for the store.

## Progress

The [runtime guide](docs/RUNTIME-GUIDE.md) covers live PTYs, foreground leases, bounded redraws, structured pipes, hold states, signals, generation checks and exit accounting. Only the offline fixture runs. A reported result cannot authorize a merge.

- `cargo test --locked --offline -p branchraft-runtime -p branchraft-providers -p branchraft-fixture-cli` passed 13 cases. Eight process tests passed three consecutive runs.
- `bash scripts/check-offline-macos.sh` passed at `7418903` with 22 Rust and 9 Node tests, network denial and two clean protocol regenerations.
- A temporary combined checkout passed 36 Rust cases and one doctest. No branch was merged. [Integration notes](plan/REVIEW-BR-03.md#integration-with-the-store) explain the overlapping manifests, lockfile and status documents.

## Remaining boundaries

The screen is partial. Current tests cover owned same-group children and simulate editor disconnect by dropping viewers. The daemon, extension, persistent linkage and real providers are separate packets. BR-04 waits on both reviews and integration. Preserve both sets of evidence and retest the actual combined commit.

Use [toolchain setup](docs/FOUNDATION.md). On the original Mac, Bash can load `source ../../work/br-tools/env.sh` from the repository root.
