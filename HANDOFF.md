# Handoff · BR-01 ready for independent review

## Next session focus

Review [BR-01](plan/FOUNDATION.md#br-01) on `work/br-01-foundation` against `0283e42`. After checking the tree and toolchain, reproduce `bash scripts/check-offline-macos.sh` from a clean checkout with warm caches. [Review evidence](plan/REVIEW-BR-01.md) lists the relevant files and boundaries.

## Context

The owner requested implementation and authorized pushing this feature branch to the private GitHub repo for review. Do not update main automatically. Foundation owns the root workspace, domain, wire, protocol, fixtures, local checks and continuity docs. Read [AGENTS.md](AGENTS.md) and [CONTEXT.md](CONTEXT.md) before editing.

## Progress

- Base `0283e42`, claim `b1cdca3`, Rust core `db09db7`, client and checks `6da4ef2`. Resolve the latest documentation checkpoint with `git log -1 --oneline`.
- 9 Rust and 9 Node tests passed, including fixture replay, TypeScript parity and the docs checker. The offline clean checkout and two regenerations passed. No live provider, billable API call or hosted CI.
- The planned daemon, storage, PTYs and UI are absent. Only the codec and single-connection portion of T02 is implemented. No application changes are pending at this checkpoint. Check local status for edits made since.

## Tooling and next gate

Use [the setup guide](docs/FOUNDATION.md). The original workspace also has disposable local toolchains outside Git. If present, run `source ../../work/br-tools/env.sh` in Bash from the repository root. Other machines should follow the pinned setup. No change to the user's default Node or Rust selection is required.

The [board](plan/BOARD.md) stays in Review until independent review and integration. BR-02 and BR-03 can become Ready together after that gate. [Takeover prompts](plan/PROMPTS.md) and the [checkpoint template](plan/CHECKPOINT.md) apply to future sessions.
