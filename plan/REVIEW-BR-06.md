# BR-06 · Worktrees, claims and snapshots

Implementation `7e5b531` on `work/br-06-worktrees` builds on `2e6dfb2` from `work/br-05-editor`. The [packet](COORDINATED-WORK.md#br-06) was reviewed at `1fa1143`. The [guide](../docs/WORKTREES.md) covers the API, constraints, dependency choices and recovery.

## Reproduced on 2026-12-22

- **Inherited editor**. The other contributor's final editor commit was already on GitHub. The original checkout was clean. At `2e6dfb2` the isolated build passed 49 Rust tests, one doctest and 14 Node tests. `npm run test:host` passed the restricted and trusted fixture walkthroughs. See [BR-05](REVIEW-BR-05.md).
- **Clean implementation**. On macOS arm64 with Apple Git 2.39.5, Rust 1.100.1 and Node 24.24.0, `bash scripts/check-offline-macos.sh` passed in a new clone with network denied except disposable Unix sockets. It ran formatting, strict Clippy, 68 Rust tests including 16 Git cases, one doctest, TypeScript checks, 14 Node tests, the editor build, documentation checks, deterministic fixture replay and two clean protocol regenerations.
- **Editor regression**. At `7e5b531`, `npm run test:host` passed again in VS Code 1.149.0. The walkthrough captured 28 images including all 18 theme, density and width combinations. Closing a tab detached, explicit stops completed, and three records were restored after disconnect without another launch. The isolated test profile uses the test-only in-memory SecretStorage harness for reload. Production OS keyring persistence was not verified by this test.

## What to inspect

| Case | Observation |
| --- | --- |
| T06 · [Scopes](../crates/domain/src/scope.rs) and [reservation](../crates/store/src/trees.rs) | Two simultaneous requests for the same path produce one writer. In a three-way race only one of an ancestor and child wins while `src/cart2/` succeeds. A conflict on the second path rolls back the first claim and assignment. Linked checkouts share claims across case and Unicode aliases. A replay returns no writer. |
| T06 · [Source and worktree](../crates/git/src/lib.rs) | A dirty source needs an explicit committed-only choice. The source index, staged and unstaged edits, untracked file and HEAD survive byte comparisons. A redirected Git worktree registry, filters, links, substituted lock, changed directory identity and hidden index flags fail closed. A failing post-checkout hook did not run. |
| T06 · [Submission](../crates/git/src/snapshot.rs) | The frozen commit contains final file contents including edits on top of a detached commit. The original index and HEAD stay intact. Either missing rename endpoint blocks submission. Ignored output, force-added ignored files, secret filenames and undeclared changes retain claims and work. No integration branch was created. |
| T15 · [Preservation tests](../tests/git/worktrees.rs) | Failed creation keeps a record. Reopening an abandoned dirty writer twice preserves the file and owner. A missing or mismatched ref stays uncertain across restart. An exact publication completes once and the revision is stable on repeat. The tests construct the journal states on both sides of ref publication and reopen the database. |

During parallel tests an immediate reopen once encountered a transient lock. The [private test factory](../tests/git/factory.rs) now retries only that error for at most one second. Three consecutive 12-thread runs of the initial 14 cases passed. The expanded 16-case suite passed directly and in the isolated build. Production locking is unchanged.

## Remaining limits

This is the library boundary for synchronous fixtures. No live agent dispatch, filesystem watcher, editor integration, promotion, cleanup or automatic recovery of held work. A separate store cannot coordinate with another store. External process termination and full T15 power-loss, daemon-kill and disk-full tests remain future hardening work. See [security](../SECURITY.md) for the trust boundary. GitHub main remains unchanged.

## BR-07 prerequisite review

Bugbot reproduced three issues at `1fa1143`. The owner authorized fixes on `work/br-07-orchestration`. Git now treats hidden index entries as potentially dirty, checks the managed root against every registered checkout and preserves the original dirty observation on a matching replay. A changed scope still conflicts. The 16 original Git cases passed before the fixes. Afterward all 19 Git cases, 17 store tests and one doctest passed with `cargo test --locked --offline -p branchraft-git -p branchraft-store`.
