# Conflict prevention and local integration

See the [BR-06 guide](WORKTREES.md) for the implemented library, recovery states and limits. The [delivery guide](DELIVERY-GUIDE.md) describes combined verification, approval, journal recovery and local promotion for the reviewed shipping fixture.

## Repository admission and path claims

Support trusted, non-bare local Git repositories with a committed baseline. Capture the resolved source commit and any dirty state. Never stash or overwrite the user's checkout. Offer a clearly labeled committed-only base when the source has edits. Refuse unsupported submodule writes, linked paths outside the root and ambiguous repository identity. Use [Git worktrees](https://git-scm.com/docs/git-worktree) under Branchraft's private data root.

- Scope entries are literal relative paths. A trailing slash denotes a subtree. Disallow absolute paths, traversal, empty components, Git metadata, unapproved symlinks and shell globs. Resolve existing parents, check filesystem case behavior and compare normalized components. Recheck after writes.
- A writer taking `src/cart/` conflicts with `src/cart/view.ts` and its ancestors. `src/cart2/` is independent. Readers use an immutable snapshot. Rename operations claim both old and new paths. Serialize admission across linked worktrees.
- Allocate a detached, owned worktree per attempt at the recorded base. Record ID, path and base. Monitor writes for early warnings. At submission inspect tracked, staged, unstaged, deleted, renamed and untracked paths using NUL-delimited Git output. Inspect new ignored artifacts separately for unsafe additions. Never automatically add ignored files, local secrets or unapproved paths.
- Processes can still reach shared Git refs from separate worktrees. An off-scope change quarantines the attempt even if produced through a shell. A stopped writer and validated frozen snapshot are mandatory. Preserve denied changes separately for the owner. File claims prevent contention among assignments, not every possible semantic conflict.

## Frozen candidates

1. Preflight that no user has checked out the integration branch. The only promotion target is `refs/heads/branchraft/integration/<project-id>`, initialized explicitly at the accepted committed baseline. Keep a separate registry of owned refs. Refuse unrelated pre-existing targets. Never move main, the source branch or a remote.
2. Freeze the approved paths into an immutable local commit for each attempt. Include already committed changes relative to the assigned base. Verify the complete resulting tree against scope and object types. Keep private run refs for recovery. Disable repository hooks for internal plumbing. Do not invoke untrusted filters, custom merge drivers or unsafe submodule behavior.
3. In a fresh detached integration worktree at head **H**, incorporate each validated task delta in dependency order, stable by task ID. Compare each delta to its original base. For dependent work include only the new delta. Use Git's three-way application and stop on ambiguity. Record failures with affected paths. No automatic ours/theirs resolution.
4. Construct a final commit **C** descending from H. Bind candidate ID to H, C, ordered sources, trusted test definitions, active policy revisions, observer versions, environment identity and manifest digest. Check in another clean disposable checkout of C. Generated changes to tracked source or checks during tests invalidate evidence.
5. Check isolated task results, combined suite, scope, behavior rules and any required independent review. A single failed, absent, expired or inconclusive required check blocks promotion. Show the exact H-to-C diff. Approval names the candidate and evidence digest. A repair, new head or material rule change invalidates it.
6. Serialize promotion per project. Recheck ownership, no checkout of the target, expected H, all proof inputs, ancestry and authorization. Journal intent and use [compare-and-swap update-ref](https://git-scm.com/docs/git-update-ref) with the fully qualified owned ref, C and expected H as separate arguments. If another writer moved the branch, mark stale and rebuild. Never silently rebase verified output.

## Crash and rollback

After a crash between Git and SQLite, compare the current ref with the journal. At C finalize the missing record once. At H revalidate and request fresh approval before another attempt. At any other OID pause for review. Never blindly retry.

Retain H, C and the manifest. Reversal is a fresh tested revert candidate based on the current integration head. No force reset. Let the user merge or cherry-pick from the integration branch manually. Delete only owned, clean, detached worktrees with no live process, no unpreserved changes and no pending recovery. Keep a recoverable patch or run ref for rejected work.

## Automation after manual verification ships

An explicit per-project policy can allow automatic promotion to the same owned ref only. Require a complete deterministic suite, fresh manifest, no off-scope edits, no unresolved decisions, low-risk allowlisted paths and confirmed budget compliance. Exclude dependencies, build scripts, security-sensitive code, authentication, migrations, workflow files and rule definitions. Fail closed on unknown risk. Show every policy decision and support a global pause. No unattended external merge or push.
