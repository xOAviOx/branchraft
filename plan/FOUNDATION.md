# Implementation packets · Foundation

Each section is a single assignable unit. Read the [board](BOARD.md) for prerequisites and [test matrix](../docs/TESTING.md) for scenario IDs. A task owner proposes changes to shared contracts through the integrator. Establish the public shape before depending on another packet.

## BR-01

The **foundation maintainer** owns root toolchain files, `crates/domain`, `crates/wire`, `protocol/`, `scripts/check-docs`, `fixtures/protocol/` and initial lockfiles.

Read [architecture](../docs/ARCHITECTURE.md), [wire protocol](../docs/PROTOCOL.md) and [infrastructure](../docs/INFRASTRUCTURE.md).

1. Inventory installed tools and missing prerequisites. Pin compatible stable Rust and Node patch versions. Set up a Cargo workspace, npm workspace, ignore rules for build artifacts and secrets, and local-only test commands. Keep real provider executables and credentials out of the test environment.
2. Specify project, plan, task, agent, run and candidate IDs, typed revisions, attempt generations, failure categories, amount units and state transitions. Define which authority can request each transition.
3. Export versioned wire schema, TS types, decoder and canonical envelopes. Offer golden vectors for hello, snapshot, launch, usage, one error and a replayed mutation. Add a minimal protocol stub and a fixture command that emits a deterministic record without a model.
4. Add a Markdown link, anchor, fenced JSON and board dependency checker. Document the dependency cache setup. Keep the plan usable before external tool installation.

**Acceptance**

T01 and the codec portion of T02. Run locked tests, type checks, `npm run check:docs` and regenerate schema twice with a clean diff. Provide exact tool versions and list any checks that could not run. Do not start the UI, a remote CI pipeline or live CLI onboarding here.

## BR-02

The **persistence** contributor owns `crates/store/`, including migrations and private fixtures.

Read [data](../docs/DATA.md). Implement initial schema, constraints, one DB writer, atomic state and event append, idempotency journal, cursor replay, artifact expiry and migrations. Expose a transactional port with optimistic revisions. Simulate a crash between committed side-effect intent and completion. Add backup, restore and incompatible-version handling.

**Acceptance**

T02 storage cases and T03. Two requests sharing a key produce one effect. A different digest for that key is rejected. A failed migration leaves usable recovery material. Provide a deterministic in-memory test adapter or temporary DB fixture to other owners.

## BR-03

The **terminal runtime** contributor owns `crates/runtime/`, `crates/providers/src/fixture/` and `fixtures/cli/`.

Read [runtime](../docs/RUNTIME.md). Create a real local fake child process with controlled text, event frames, Unicode, alternate screen, latency, exit and failure behaviors. Implement process ownership, PTY and pipe modes, bounded read model, one writer, multiple viewers, interruption and exit accounting. Keep provider parsing behind a trait.

**Acceptance**

T04 in a local runtime harness and the fake stream cases of T05. A slow reader cannot stall another run. A detached job continues. Stop cleans descendants and preserves unsaved work. Record limitations in terminal emulation before UI integration.

## BR-04

The **daemon integrator** owns `crates/daemon/`, `crates/cli/`, `tests/ipc/`.

Read [protocol](../docs/PROTOCOL.md), [security](../SECURITY.md) and [architecture](../docs/ARCHITECTURE.md). Compose the runtime and store. Implement single-instance startup, local access checks, hello, project snapshot, watch, agent operations, console attachment and doctor. Reconcile partial starts before accepting new launches. Limit this milestone to fixtures in owned scratch directories. No external CLI admission yet.

**Acceptance**

T02, T03, T04 and socket portions of T16 across processes. Two concurrent clients see one daemon. Reconnect replays events without repeating actions. A lost daemon yields a truthful interrupted state. Publish CLI examples and protocol fixtures for the extension owner.

## BR-05

The **editor integration** contributor owns `extension/` and `tests/host/`.

Read [UI](../docs/UI.md) and [Facade study](../docs/FACADE.md). Contribute activity view, commands, filters, pins, compact and comfortable states, safe webview bridge, quick picks and a native terminal per interactive run. Project managed-job output as read-only. Defer real provider actions until adapters are ready. Implement trust gating before activation side effects.

**Acceptance**

T08, T09 and webview cases of T16. Record editor version, keyboard walkthrough, light/dark/high-contrast captures and narrow-state checks. Reload the window while two fixture workers run. Confirm closing a tab never stops the worker or steals focus.
