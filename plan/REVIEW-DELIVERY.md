# BR-11 through BR-15 · Delivery review

The combined feature branch `work/br-11-delivery` builds from the reviewed and published BR-10 tip `341af12`. Parallel workers supplied checks, the compact editor and release tooling. The integrator reviewed the boundaries and added the delivery journal, promotion flow, repair policy and recovery tests. [Assignments](checkpoints/BR-11-15.md) retain the original worktree scopes.

The last production implementation commit is `e9ce46b`. Later validation changes cover the webview journey and a SQLite capacity fault. The final branch tip and source archive include the complete documentation. Local main remains `2e6dfb2` and GitHub main remains `17108cf`.

## BR-11

[Promotion scenarios](../tests/promotion/flow.rs) demonstrate individually green cart and quote snapshots that fail together. Under both approved policies, a bounded repair produces a new candidate with 42 successful fixed cases. A new target head, changed rule, substituted digest, missing approval or paused queue cannot publish the old result. The complete H-to-C diff is visible before approval. Only the owned local integration ref advances. The source main and checkout stay unchanged.

[Crash boundary tests](../crates/orchestrator/src/delivery_tests.rs) reopen the store before and after the journalled ref update. Before the update the old head remains and approval is withdrawn. After it, finalization completes once, even if a policy event arrived before SQL recorded completion. Initialization has its own intent. A modified check checkout is retained and cannot supply evidence. A separate [SQLite capacity test](../crates/store/src/tests.rs) forces `SQLITE_FULL` without filling the machine’s filesystem. The failed operation leaves task count and replay cursor unchanged. After capacity is restored, the prior receipt still replays and new work succeeds.

Recovery tests inject the process boundary by dropping and reopening the coordinator at the exact persisted intent. The installed runtime rehearsal separately terminates and restarts a daemon. Arbitrary machine power loss at every instruction is outside this evidence.

## BR-12

The [trusted runner](../crates/checks/src/runner.rs) executes exact reviewed source constants using a fixed interpreter, argument list, environment, deadline and output bound. The executable and registry are hashed with the observer versions. General generated sources, symlinks, hard links and malformed observations fail closed. The tests exercise a real process timeout, output overflow, redaction and unstable replay detection.

The fixed shipping grid has 42 cases and 11 disagreements before repair. The first and bounded-shrunk witness is subtotal 10000, coupon 1, cart free and quote 800. Pair comparison and the independent policy oracle are distinct gates. After/after under the Before rule has zero pair disagreements and eleven failures per implementation. Seeded extra samples and repeated replay are included. The [standalone example](../crates/checks/examples/replay.rs) reproduces the counts.

## BR-13

The [editor integration](../extension/src/host/plan-controller.ts) keeps named task rows in the narrow sidebar. The secondary editor page holds routes, scopes, checks, memory, usage, decisions and diff controls. Host dialogs separately approve the plan, initialize the target, choose a rule, approve the exact proof and promote it. The page sends only its current generation and an action index. Tests reject forged or stale actions and escaped HTML remains text.

The focused `npm run demo:fixture` completed the [shipping journey](../tests/journey/shipping.mjs), including a real owner confirmation flow and a local handoff document. The full editor script additionally checks Workspace Trust, native terminals, navigation, themes, widths, densities, detach and reconnection using disposable profiles. Production Keychain persistence remains outside the ephemeral test vault.

## BR-14

[Bounded repairs](../crates/store/src/delivery.rs) use the approved plan’s repair and attempt limits. The fixture permits one repair round and four attempts. A new rule after that round cannot spend another attempt. An unchanged repair candidate is rejected as no progress.

[The automation policy](../crates/policy/src/automation/mod.rs) is disabled by default. Explicit opt-in admits only the two reviewed shipping paths, complete fresh proof, the expected head, matching context, known zero marginal fixture cost and established containment. Tests reject missing gates, unknown cost, a moved head and dependency paths. The positive fixture uses the same approval journal and Git compare-and-swap. Pause blocks new dispatch and publication.

## BR-15

The network-denied `npm run package:local` rehearsal built a macOS arm64 VSIX from a committed source archive. It checked four binary fingerprints, architecture, local signatures, notice texts, source digests and every installed file. A temporary VS Code profile installed version 0.1.0, a synthetic 0.1.1 upgrade and the original version again. Five release-profile backup, restore and migration rollback cases passed.

Installed binaries exercised four concurrent terminal sessions, 14660 input bytes, twelve snapshots, four detach/reconnects and a daemon restart with exactly four retained run records. The sample measured median snapshots at 12.72 ms and reconnects at 12.337 ms. These describe one Mac run and are not performance targets. Local artifacts carry the exact producing commit and sanitized measurements.

## Validation

Use macOS arm64, Apple Git 2.39.5, Rust 1.100.1, Node 24.24.0, VS Code 1.149.0 and populated [offline caches](../docs/FOUNDATION.md).

- The isolated clean build at `e9ce46b` passed 144 Rust tests, one doctest, 19 Node tests, strict Clippy, documentation, editor build, fixture replay and two clean schema regenerations. The later SQLite capacity test passed independently. The final isolated record verifies the complete tip.
- The package rehearsal at `e9ce46b` passed with external networking denied and a scoped disposable Unix socket exception. Its manifest records wire v1 and SQLite v12. The local output directory retains the manifest and measurements. The source archive includes review notes and reproducible commands.
- The full `npm run test:host` passed with restricted and trusted profiles and 34 captures. The focused shipping journey passed as well. [The handoff](../HANDOFF.md) records the current integration and artifact procedure.

## Corrections found during integration

Draft delivery inspection initially required plan approval. A regression now verifies that an owner can inspect the draft while execution remains gated. A clean offline run exposed a macOS nested-sandbox restriction when the outer profile had a Unix socket exception. The runner retains that exact trusted harness exception. Normal daemon children use the profile that denies all networking.

The initial package load sample treated a transient PTY backpressure refusal as fatal. It now retries that explicit refusal with the same byte suffix and sequence within a fixed deadline. Ambiguous writes are not retried. A simultaneous installer and GUI run lost its test window, so those rehearsals run sequentially. The first integrated editor attempt retained an obsolete webview frame. The journey now reacquires the current frame across HTML refresh and verifies a handoff opened in the editor.

## Release boundaries

The result is the planned offline fixture release. Live provider compatibility and account use remain disabled and unverified. Shipping checks execute four reviewed module variants. Arbitrary repository code execution requires a separate isolation design. The package was installed in a temporary profile and was not published. Marketplace distribution, non-macOS support, notarization and production Keychain persistence remain outside this validation. [The release guide](../docs/RELEASE.md) describes local installation and compatible backup rollback.
