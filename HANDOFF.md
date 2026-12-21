# Handoff · BR-05 editor

## Next session focus

Connect the [BR-05](plan/FOUNDATION.md#br-05) editor after addressing the four BR-04 client integration findings.

## Context

The owner requested a BR-04 review and a Facade-style editor, with an offline-checked feature push. The editor integrator owns `work/br-05-editor` from `6bb40a5`, extension, host tests, required bridges and shared documents. No inherited edits. Main and the original BR-04 branch stay unchanged.

## Progress

The clean macOS offline gate passed at the BR-04 tip with 48 Rust tests, a doctest, nine Node tests and two clean regenerations. Review identified an unconfirmed exit loop, loss of managed records on retirement, ambiguous run ordering after reload and a possible final-output race. Preserve the original [BR-04 evidence](plan/REVIEW-BR-04.md). Checkpoint `d0f9143`. In progress, migration 006 stores normalized managed facts. New `run.output` and insertion ordering support editor reload. The terminal polls once after observing closure. An uncertain exit enters guarded recovery. Editor pairing stores a verifier and uses a private input pipe. All 10 IPC tests, 17 store tests, the store doctest and Clippy passed. Next implement the editor and run [editor acceptance checks](docs/TESTING.md). In the original workspace use `source ../../work/br-tools/env.sh` from Bash. Never launch live providers.
