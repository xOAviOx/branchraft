# BR-01 · Review evidence

**Status** — Implementation and author verification complete. Independent review and integration pending. Base `0283e42`. Review branch `work/br-01-foundation`. Implementation commits `db09db7` and `6da4ef2`. The later documentation checkpoint records the results.

## What changed

Two Rust workspace crates define typed values, lifecycle permissions and v1 message formats. A deterministic stdin/stdout fixture consumes shared records. The npm workspace generates TypeScript definitions from the Rust schema and validates client frames. Local checks cover the protocol, documentation and offline build.

## Evidence

| Check | Result |
| --- | --- |
| `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | Passed. |
| `cargo test --workspace --locked --offline` | 9 passed. Four domain tests and five wire tests. |
| `npm test` | Strict TypeScript compilation and 9 Node tests passed. Six protocol and three documentation cases. |
| `npm run check:docs` | Internal links, headings, fenced data and the 15-task graph passed. |
| `npm run check:foundation` | Passed. Two synthetic CLI runs matched the same record. Nine input frames produced the expected eleven output frames. |
| `bash scripts/check-offline-macos.sh` | Passed in a fresh local Git clone under network denial with warmed caches. Both regenerations left the checked-in files unchanged. |

The initial host used macOS arm64, Rust and Cargo 1.100.1, Node 24.24.0, npm 11.21.3, Git 2.49.0. No model inference or external CI was used. [Setup and commands](../docs/FOUNDATION.md).

## Scope of acceptance

- **T01** verified on the committed macOS fixture path. No installed provider is used. Normal package downloads are needed for a cold cache.
- **T02** codec and single-peer behavior only. The shared corpus has 23 accepted and 23 rejected frames. It covers stale revision, replay, key conflict, invalid framing and version negotiation. Two concurrent clients, durable effects, subscription gaps and reconnect recovery depend on BR-02 and BR-04.
- No UI, PTY manager, database, socket service, real authorization, real model or automatic merge ships here. The fake credential has no privileges outside the in-memory stub.

## Review focus

Check [transition rules](../crates/domain/src/lifecycle.rs), [replay admission](../crates/wire/src/fixture.rs), [client decoding](../protocol/src/codec.ts) and the [negative corpus](../fixtures/protocol/rejected.txt) against [BR-01](FOUNDATION.md#br-01). Review for missing authorization checks at the future boundary, schema drift, actual offline behavior and invalid mutation replay. After independent review and integration, mark BR-01 Done and BR-02 and BR-03 Ready together.
