# Handoff · BR-03 in progress

## Next session focus

Build the local child and parsing interface for [BR-03](plan/FOUNDATION.md#br-03) on `work/br-03-runtime`. Check `git status --short --branch` before resuming.

## Context

The owner requested BR-03 and a feature branch push after offline verification. Base `17108cf` is the BR-01 merge. The [BR-02 store](https://github.com/xOAviOx/branchraft/tree/work/br-02-store) remains separate at `916fdcb`. Preserve its handoff and reconcile shared files when integrating. No other local worktree or pending edits at takeover.

## Progress

The runtime role owns `crates/runtime`, `crates/providers`, `fixtures/cli`, workspace registration and continuity docs. Reviewed [runtime](docs/RUNTIME.md), [security](SECURITY.md) and [T04 and T05](docs/TESTING.md). Only the claim and context are pending. No runtime tests yet. Use offline fixtures and no live model.

## Setup

Select the [pinned tools](docs/FOUNDATION.md). The original Mac can run `source ../../work/br-tools/env.sh` in Bash from the repository root.
