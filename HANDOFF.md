# Handoff · BR-03 in progress

## Next session focus

Rerun the clean offline gate on the final implementation for [BR-03](plan/FOUNDATION.md#br-03) on `work/br-03-runtime`. Check `git status --short --branch` before resuming.

## Context

The owner requested BR-03 and a feature branch push after offline verification. Base `17108cf` is the BR-01 merge. The [BR-02 store](https://github.com/xOAviOx/branchraft/tree/work/br-02-store) remains separate at `916fdcb`. Preserve its handoff and reconcile shared files when integrating. No other local worktree or pending edits at takeover.

## Progress

The runtime role owns `crates/runtime`, `crates/providers`, `fixtures/cli`, workspace registration and continuity docs. Reviewed [runtime](docs/RUNTIME.md), [security](SECURITY.md) and [T04 and T05](docs/TESTING.md). Claimed at `dd93c5b`. Added workspace registration, lockfile and local child under `fixtures/cli`. The offline fixture build and manual split-stream smoke passed. Child scaffold at `b25cc85`. Added the runtime owner, bounded terminal, event parser and fixture adapter. Four unit tests passed under locked offline Cargo. Runtime core at `fe18af7`. Seven more integration cases passed after separating the Darwin zombie-group signal result from reaping and the post-exit group check. The network-denied clean build passed at `14c4173`. A follow-up closes PTY handles on exit and bounds output drain time. All eight updated process cases passed three consecutive runs. All 13 focused cases passed, including the drain deadline. Repeat the full offline gate. Use offline fixtures and no live model.

## Setup

Select the [pinned tools](docs/FOUNDATION.md). The original Mac can run `source ../../work/br-tools/env.sh` in Bash from the repository root.
