# BR-06 worktrees and local snapshots

The [Git library](../crates/git/src/lib.rs) implements the admission and freezing parts of the [Git protocol](GIT.md). It operates on trusted local fixture repositories. The VS Code panel continues to use the built-in fixture daemon. [BR-07](PLANS.md) adds a CLI and MCP fixture using this library. External providers and promotion remain disabled.

## Reproduce on macOS

With the [pinned tools and caches](FOUNDATION.md), use the repository root.

~~~sh
cargo test --locked --offline -p branchraft-domain
cargo test --locked --offline -p branchraft-git --test worktrees
~~~

The [factory](../tests/git/factory.rs) initializes a temporary repository with a committed main, a dedicated SQLite home and a separate worktree root. No remotes, user Git identity or checkout changes are required. The [integration tests](../tests/git/worktrees.rs) show the entire call sequence.

## Admit one assignment

1. A trusted host opens `Store` and passes a canonical local checkout and a private root outside it to `Repository::open`. The root must be owned by this user and inaccessible to group and others. The library can create the last directory. The Git common directory and device/inode identity tie linked checkouts to one project in this store. Use a single store for that project. A changed baseline requires reconciliation.
2. `DirtyPolicy::Refuse` rejects local changes, including ignored output. An explicit `CommittedOnly` choice starts at the captured commit and records the dirty flag. Recheck at admission. No stash, reset or checkout runs on the source.
3. Queue a fixture task with human authority. Submit its current revision, run, agent, mutation key and literal scopes in an `Assignment`. A slash at the end means descendants. Claim `src/cart/` for the directory or `src/cart/view` for that file. An exact file claim grants no children. Declare both ends of a move.
4. The [scope parser](../crates/domain/src/scope.rs) uses Unicode normalization and case folding for conflicts even on case-sensitive filesystems. Permission checks also use the detected worktree case behavior. The [store](../crates/store/src/trees.rs) serializes task assignment, claim checks, the entire set of reservations, the pending operation, ownership token and event in one transaction. A busy path rolls everything back.
5. A fresh reservation creates one detached, locked worktree at the captured base and records its identity. Only `Admission::Fresh` returns a single-use `Writer`. `Replayed` returns a journal record. It cannot start a second writer. Paths and ownership tokens are private host data.

## Inspect, retain or freeze

`inventory` reads durable records without changing files. `inspect` checks the expected root, common directory, device/inode, detached HEAD, Git pointers and lock token. It lists the committed delta from the base, staged and unstaged changes, deletions, untracked files, ignored output and violations. Rename detection is disabled to check both paths independently. The host can call inspect before submission. No filesystem watcher runs yet.

`Writer::quarantine` preserves the directory and claims. `Writer::freeze` consumes the synchronous fixture writer and checks the full change set. Rejected changes stay in place. An approved scope only grants permission to write. It confers no approval to integrate. The [snapshot code](../crates/git/src/snapshot.rs) builds the final on-disk contents in a scratch index. It checks the complete tree and base-relative delta, then creates a commit with the assigned base as its sole parent. Intermediate history stays in the detached worktree. The original staging index and HEAD remain intact.

| Journal phase | Evidence and recovery |
| --- | --- |
| `allocated` | SQLite holds claims, token and destination before Git starts. A failed creation or interrupted start stays held. |
| `ready` | Git ownership and the directory identity were observed. A lost writer is interrupted on restart. |
| `held` | Inspect the journal and preserved files. A lock mismatch, missing directory or changed identity prevents trusted inspection. Never reuse, delete or release an uncertain writer automatically. |
| `sealing` | The proposed commit and an all-zero expected OID are durable. Git can create only the new local `refs/branchraft/runs/<token>` ref. Recovery never reruns that write. |
| `frozen` | `reconcile` verified the published OID, parent, tree, scope and ownership. SQLite records the proof, releases claims and advances the task to checking exactly once. No checks have passed by virtue of this transition. |

If publication is uncertain, preserve the journal and the locked directory. `reconcile` can finalize an exact match. An absent or different ref keeps admission blocked for review. If the source baseline moves, recover the inventory through `Store::worktrees` using the original project ID. No automatic repair, cleanup, promotion, main update or push exists in the library.

## Boundaries

- The host must establish workspace trust. Worktrees share Git metadata. The fixture writer has no live process. A future runtime must prove all writers stopped before calling freeze. Same-user adversarial mutation, sandboxing and multiple independent stores are outside this guarantee.
- Git runs from `/usr/bin/git` with a cleared environment, local identity, hooks disabled, network protocols disabled and no global or system configuration. Unsupported configurations include filters, conditional includes, partial clones and alternates. The library rejects submodules, symlinks, hardlinked files, hidden index flags, ambiguous trees and non-UTF-8 paths. Inspection caps Git output at 8 MiB per command and the directory walk at 100,000 entries and 96 nested separators.
- The [local checks](../crates/git/src/repo.rs) reject new ignored output and common credential filenames. They cannot detect arbitrary secrets in ordinary file contents. Keep fixtures synthetic. Do not export raw paths or credentials to clients.

## Dependency record

The [lockfile](../Cargo.lock) pins `unicode-normalization` 0.1.26 (MIT or Apache-2.0 with Unicode-3.0 data) for canonical decomposition and composition, `caseless` 0.2.2 (MIT) for default Unicode case folding and transitive `tinyvec` 1.13.3 (Zlib, Apache-2.0 or MIT) for normalization buffers. The simpler alternative is to restrict scopes to ASCII and reject other paths. The offline commands above exercise composed, decomposed and case aliases. The Git crate reuses the existing workspace store, domain types, SHA-256, rustix, tempfile and thiserror. No Git binding or service is needed.
