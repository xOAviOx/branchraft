# Handoff · Branchraft planning baseline

## Next session focus

The requested deliverable is a planning repository. No product code has been authorized in this session. On the first request to implement, start with [BR-01](plan/FOUNDATION.md#br-01). Establish the offline contract and test fixture before a live provider or UI.

## Context

- Repository [xOAviOx/branchraft](https://github.com/xOAviOx/branchraft), default branch `main`. Use `git log -1 --oneline` to identify the exact planning snapshot.
- The portable owner brief is [CONTEXT.md](CONTEXT.md). Contributor rules live in [AGENTS.md](AGENTS.md).

## Progress

- Inspected upstream source, reference screenshot, styles and terminal lifecycle. Findings and pinned links are in [the source study](docs/FACADE.md).
- Specified the technical boundaries, checks and build order. No code, CLI integration, running daemon or product tests are present in this baseline.

## Decisions

The [decision record](docs/DECISIONS.md) covers the extension-first design, local-only costs, independent implementation and approval policy. Use the fake provider by default.

## Open tasks

1. Check [the board](plan/BOARD.md) and the actual tree for changes after this handoff.
2. When building is requested, claim the earliest ready task and verify its exit criteria.
3. Keep this file under a two-minute read. Replace this checkpoint at the next integrated milestone using [the template](plan/CHECKPOINT.md).

## Local prerequisite note

The initial machine check found Git and VS Code. Node 22 was active. Rust and Cargo were not on the current PATH. Recheck the target machine before BR-01. No toolchain is required for this documentation review.

## Suggested skills

- `handoff`, if available, to resume this checkpoint. Other assistants can read these files directly.
- `webapp-testing` for isolated panel interactions later. The extension also needs a real VS Code host test.

## Artifacts

| Purpose | File |
| --- | --- |
| Full document map | [Index](docs/README.md) |
| Implementation sequence | [Board](plan/BOARD.md) |
| Restart and review prompts | [Prompts](plan/PROMPTS.md) |
