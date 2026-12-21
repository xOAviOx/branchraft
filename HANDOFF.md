# Handoff · BR-02 in progress

## Next session focus

Implement [BR-02](plan/FOUNDATION.md#br-02) on `work/br-02-store` starting with the versioned SQLite store and offline fixtures. Check `git status --short --branch` for pending edits.

## Context

[BR-01](plan/REVIEW-BR-01.md) landed in [PR #1](https://github.com/xOAviOx/branchraft/pull/1) at `17108cf`. The local tree matched that merge. The owner requested the next part. Persistence owns `crates/store/`, workspace dependency registration and project continuity files. BR-03 is available separately.

## Progress

Verified the base, task packet and local toolchains. No BR-02 test results yet. Only the claim and context docs are pending. Read the [schema and recovery contract](docs/DATA.md), [acceptance matrix](docs/TESTING.md) and [coordination rules](plan/COORDINATION.md). No live agents or paid services.

## Setup

Select the [pinned toolchain](docs/FOUNDATION.md). On the original Mac, Bash can load `source ../../work/br-tools/env.sh` from the repository root. Keep the production user profile untouched.
