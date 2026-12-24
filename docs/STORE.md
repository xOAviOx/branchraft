# SQLite store · BR-02

The [store crate](../crates/store/src/lib.rs) implements the persistence part of the [data contract](DATA.md). It runs locally on macOS with no service or credentials. The [BR-04 daemon](DAEMON.md) uses this store. The original wire fixture remains an independent in-memory exercise.

## Run the tests

Use the [pinned toolchain and cache instructions](FOUNDATION.md). Refresh the Cargo cache with `cargo fetch --locked` once for the new lockfile. With the cache warm, run from the repository root.

~~~sh
cargo test --locked --offline -p branchraft-store
cargo test --locked --offline -p branchraft-store restart_after_intent_and_restore
npm run check:foundation
~~~

The [temporary fixture](../crates/store/src/fixture.rs) opens a real SQLite database and registers project `p1` at sequence zero. Pass a **new child path** under a temporary directory. Keep the directory alive until all handles have dropped. The Rust example runs as a documentation test.

## Daemon integration

1. Call `Store::open` on a dedicated local state directory. New directories use mode 0700 and files 0600. The store rejects shared, foreign-owned or symlinked final paths and checks SQLite side files. Hold one store for the daemon lifetime. Clones use the same writer and bounded 64-request queue. A second writer receives `Locked`. Run these synchronous calls off the async executor.
2. Call `register` with trusted canonical checkout metadata. The device and common directory identify one project. Reopening checks the supplied identity. The host owns path validation and workspace trust. These fields never come from model output.
3. Build an `Actor` from verified principal and authority. Pass the same mutation key on every retry. The [journal](../crates/store/src/journal.rs) hashes a versioned serialization of the role and typed command, including expected revisions. Preserve field order and encoding or migrate existing receipts before changing them. The key is scoped to project and principal. Only the human authority can approve decisions.
4. Publish an event after `apply` returns `Commit::Applied`. BR-04 wraps `PrepareStart` in `LaunchFixture`. Only a fresh admission followed by a committed `ArmFixture` may dispatch. On `Replayed`, return the original receipt without dispatching or publishing again. On a different request under the same key, surface `KeyConflict`. On `Stale`, refresh the revision. A queue rejection means the writer did not admit the request.
5. Observe fixture startup outside SQL. Record `Started` with the run ID and generation. A reopened store interrupts both pending and acknowledged live starts and holds claims. Read the snapshot to find them. Until all uncertain writers for that project are reconciled, new admissions are blocked. Existing runs can still record shutdown or Git recovery evidence. Only send `ConfirmStopped` after independently establishing termination for the same generation. Supply the digest of the evidence. The store validates identity and records the digest. It cannot inspect a process. The task becomes blocked and a fresh attempt requires an explicit scheduling decision.
6. For reconnects use [snapshot and replay](../crates/store/src/read.rs). Start just after the snapshot cursor, read at most 256 events per page and advance only through the last event consumed. A gap, future cursor or expired prefix returns `Resync`. Take a fresh snapshot. The daemon applies a 256-event lag limit before replay and on each poll.

For [provider usage](PROVIDERS.md), call `ingest_usage` with the current generation and the complete observed prefix before finalizing the run. On retry, exact duplicates are harmless and a changed measurement for the same source and ID aborts the transaction. Query `observed_usage` for a single attempt. A missing baseline or missing tokens leave the allocation incomplete. [Tests](../crates/store/src/tests.rs) cover rollback and recovery.

## Backup and recovery

The [database module](../crates/store/src/database.rs) uses foreign keys, a two-second busy timeout, WAL and synchronous FULL. Version 1 establishes operational identity and the journal. Version 2 adds evidence and cache metadata. Version 3 tracks whether those files are present. Version 4 adds the exited state while preserving foreign keys and existing claims. Version 5 records the writer lock digest before spawning. Version 6 limits persisted fixture output to managed runs. Version 7 adds [worktree ownership and recovery](WORKTREES.md). Version 8 adds [coordination state](PLANS.md) including approved revisions, parent requests and separate delivery and acknowledgement. Version 9 adds [measurements](PROVIDERS.md), version 10 binds [reviewed memory](MEMORY-GUIDE.md) and version 11 records [routes and charges](ROUTING-GUIDE.md). An older unidentified writer stays quarantined. Each script is ordered, embedded and recorded with a SHA-256 checksum. Append a new script for future changes.

`Store::backup` writes a new `backup-v<version>-<n>.sqlite3` under the private home. Before an existing database is upgraded, the writer checks available space, uses the SQLite online backup API, verifies the copy and flushes it. The remaining upgrades share one transaction. A failed script leaves the previous database and verified backup intact. A newer version or mismatched migration history blocks opening. Keep the originals and use a compatible build.

Call `Store::restore(backup, fresh_home)` with a new path. Restore verifies the source, copies it via SQLite and applies any pending migrations. Never overwrite the active home or copy a live database file in isolation. Inspect the restored snapshot and resolve uncertain writers before switching homes. A restored copy must stay isolated from real dispatch until the original writer is stopped.

## Retention and limits

The [cache](../crates/store/src/artifacts.rs) accepts sanitized bodies under opaque IDs. The fixture daemon runs `expire` on startup and hourly. It removes the old event prefix after 30 days, detaches expired message bodies and sweeps unprotected, unreferenced files after seven days. A claim on a file by a check or a protected flag keeps it. A full 100 MiB project budget returns `Limit`. Cleanup refuses substituted files and mismatched digests. Investigate such files before retrying. There is no automatic deletion of backup files.

Backups contain database records and digests only. Cache files stay in the original private home. On startup, missing bodies stop consuming quota. Missing or corrupt passing proofs make affected checks inconclusive and active candidates stale. Retain approved decisions, promotion history and idempotency records independently of replay history.

The [Git journal](../crates/store/src/trees.rs) checks every active write claim by normalized component boundaries. Fixture lifecycle callbacks cannot advance or release a Git writer. See [the board](../plan/BOARD.md) for remaining scheduling, search and candidate verification work. The store does not execute Git, launch providers or authorize a client.

## Dependency review

[Cargo.lock](../Cargo.lock) pins the full graph. The focused offline command above covers all additions. Existing serde, serde_json and domain types are reused.

| Addition | Purpose and license | Alternative considered |
| --- | --- | --- |
| rusqlite 0.44.0 and libsqlite3-sys 0.41.0 | MIT bindings. Bundled public-domain SQLite with online backup. | System SQLite varies across installations. |
| rustix 1.1.6 | MIT or Apache-2.0, also offered under Apache-2.0 with LLVM exception. UID, no-follow opens and filesystem space queries. | Direct platform calls would require unsafe code. |
| sha2 0.11.3 | MIT or Apache-2.0. Stable request, artifact and migration digests. | Standard collection hashes do not define durable encodings. |
| thiserror 2.0.21 | MIT or Apache-2.0. Typed storage errors with safe display text. | Handwritten error, display and conversion implementations. |
| tempfile 3.27.0 | MIT or Apache-2.0. Test-only isolated directories. | Manual name allocation and cleanup across failed tests. |

A cold machine needs the platform C compiler to build bundled SQLite. No network is needed for the warm build. Review new build scripts and licenses with `cargo metadata --locked --offline --format-version 1` when changing versions.
