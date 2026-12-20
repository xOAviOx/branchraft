# Implementation packets · Verification and delivery

Follow [board dependencies](BOARD.md) and the [acceptance matrix](../docs/TESTING.md). Integrate changes through the module owner. The designated integrator coordinates work crossing more than one module.

## BR-11

The **verification and integration** contributor owns `crates/checks/`, `crates/git/src/integration/` and `tests/promotion/`.

Read [Git protocol](../docs/GIT.md) and [security](../SECURITY.md). Implement a trusted check registry with executable, argument vector, timeout, allowed environment, working directory and digest. Use a clean isolated fixture per check. Capture bounded, redacted evidence. Build combined candidates and local approval flow. Validate the exact approved result, queue updates and recover partial operations. Manual promotion only. Require independent review when specified by the plan.

**Acceptance**

T14 and T15. Show an independently green pair that fails together. Change the target between approval and promotion. Prove no stale change moved a ref. Capture the journal before and after a crash and demonstrate recovery without touching the user's active branch.

## BR-12

The **behavioral verification** contributor owns `tools/probes/`, `fixtures/shipping/`, `crates/checks/src/behavior/` and `tests/behavior/`.

Read [Counterexample](../docs/COUNTEREXAMPLE.md). Implement deterministic fixture functions with different signatures, typed observations, shared input generator, policy comparison, evidence bundle, replay and decision invalidation. Register the independent oracle separately. Add seeded generation and shrinking only after the fixed grid passes. Expose a typed decision event for the editor. Never let a provider choose the approved answer.

**Acceptance**

T13 including equal-but-wrong and flaky results. Verify the first witness, all 42 inputs and counts for both policies. A changed rule invalidates the old approval. No dependency on earlier demos outside this repository.

## BR-13

The **vertical integration** contributor owns `extension/` after BR-05, `scripts/`, `tests/journey/` and narrow composition changes approved by the integrator.

Connect plan preview, provider reasons, scopes, usage, memory, task details, checks, diff links and human approval to the compact interface. Supply the local suite and fixture demo commands described in [infrastructure](../docs/INFRASTRUCTURE.md). Keep secondary controls off the default row. Replace temporary stubs with the versioned ports.

**Acceptance**

Run T01–T14, T16 and T18 as applicable. Start two fixture workers from a plan, reproduce the coupon disagreement, choose a policy, submit the correction, retest, approve C, then export a handoff. Verify no network, paid calls or original branch edits. Save a repeatable walkthrough and remaining limits.

## BR-14

The **policy and safety** contributor owns `crates/policy/src/automation/`, `crates/orchestrator/src/repair/` and `tests/automation/`.

Implement bounded repair attempts, no-progress detection and an explicit opt-in policy for low-risk local promotion. Require fresh eligibility, complete proof, allowlisted paths, correct target and unchanged policy. Exclude high-risk changes and uncertain containment. Any denial falls back to human review. Add an immediate dispatch pause. Do not introduce network operations.

**Acceptance**

T10, T14–T17 automation cases. Demonstrate default manual behavior, one permitted fixture, one newly changed head, one exhausted retry, one unknown cost and one forbidden dependency change. None of the negative cases may promote.

## BR-15

The **release maintainer** owns `scripts/package/`, `tests/release/`, release notes, dependency notices and reviewed integration fixes.

Read [infrastructure](../docs/INFRASTRUCTURE.md) and [testing](../docs/TESTING.md). Bundle a local VSIX for the tested macOS architecture, include matching daemon and CLI, record toolchains and checksums and verify clean install, backup, restore and rollback. Profile terminal load and reconnect behavior. Document tested support and known gaps.

**Acceptance**

T01–T18 with evidence for every applicable case. Verify a clean offline run, no credentials or private history in the bundle, no hosted CI, and no accidental distribution. Leave live-provider compatibility explicitly unverified unless separately authorized and exercised. Do not publish the VSIX.
