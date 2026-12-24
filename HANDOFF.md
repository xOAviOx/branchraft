# Handoff · Offline delivery release

## Next session focus

Review [BR-11 through BR-15 evidence](plan/REVIEW-DELIVERY.md), the [delivery walkthrough](docs/DELIVERY-GUIDE.md) and the [local package guide](docs/RELEASE.md). The planned fixture release is implemented. Live AI integration and general repository execution remain separate work.

## Context

The owner requested the remaining milestones in parallel, with feature pushes after offline checks. The combined branch is `work/br-11-delivery` from reviewed BR-10 `341af12`. After feature delivery, the owner authorized merging the reviewed branch into GitHub main. The earlier main constraint applied during feature development. Local main was `2e6dfb2` at that handoff. Read the live refs at takeover. The last production implementation is `e9ce46b`. Resolve the documentation and test tip with `git rev-parse HEAD`. On the original Mac, Bash can use `source ../../work/br-tools/env.sh`.

## Delivered

- [Migration 012](crates/store/migrations/012_delivery.sql) binds exact snapshots, memory, registry, observations and approvals. Git initialization and promotion have durable intents. Recovery observes the target and never repeats the ref update.
- [Counterexample](crates/checks/src/probe.rs) reproduces 11 disagreements in 42 cases, compares a separate oracle and retains replay and bounded shrinking evidence. The [runner](crates/checks/src/runner.rs) executes four exact reviewed source variants.
- The compact sidebar and secondary editor page connect plan, scopes, routes, usage, memory, checks, diff, policy choice, bounded repair, approval, local promotion and a handoff document.
- Repairs respect the approved limits. Automation is explicitly disabled by default. Its fixture-only opt-in uses the same verified ref path.
- [Packaging](scripts/package/local.sh) builds a local macOS arm64 VSIX with four matching binaries, notices, source digests and checksums. The installer rehearsal uses a temporary profile.

## Evidence

The clean network-denied build at `e9ce46b` passed 144 Rust tests, a doctest, 19 Node tests, strict Clippy and two clean protocol regenerations. The added SQLite capacity regression separately passed. The final tip is required to pass the same clean gate before push.

The complete `npm run test:host` passed with disposable restricted and trusted VS Code profiles and 34 captures. The focused `npm run demo:fixture` also passed. Its locator now reacquires webview frames after refresh.

The offline package rehearsal passed five release-profile storage checks, a clean installation, synthetic upgrade and rollback, and four installed terminal sessions with detach, reconnect and daemon restart. The release output directory under `dist/release` carries the exact producing commit and measured results. Run the graphical walkthrough and installer rehearsal sequentially.

## Limits

All provider runs are local fixtures. Live compatibility, general untrusted code isolation, notarization, marketplace distribution, non-macOS support and production Keychain persistence were outside this validation. General billing remains separate from estimates. A policy decision never approves a merge.

No parallel workers remain active. The [assignment record](plan/checkpoints/BR-11-15.md) lists their worktrees. Their temporary Cargo manifest edits remain in those worker checkouts for provenance and were excluded from integration. Do not discard unfamiliar work or push those worker branches without review.
