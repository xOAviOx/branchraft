# BR-05 · Editor integration and review evidence

**Ready for independent review.** Branch `work/br-05-editor` from base `6bb40a5`. It resolves the four BR-04 integration findings and contributes the [UI](../docs/UI.md) surface. Main and the original BR-04 branch stay unchanged.

## Change history

- `d0f9143` claims the work and records the BR-04 acceptance review.
- `f681cc8` resolves the four BR-04 findings: migration 006 persists normalized managed facts, `run.output` and insertion ordering support reload, the terminal polls once after observing closure, and an uncertain exit enters guarded recovery. Editor pairing stores a verifier over a private input pipe.
- `72991fa` builds the activity view, guarded quick picks and native editor sessions.
- `f3f315b` exercises real editor trust, tab lifecycle, density and visual checks in VS Code.
- The final commit adds the restricted and memory-mode walkthroughs, the long-name and disconnected cases, and this record.

## Checks performed

macOS arm64 (27.3.0), Rust and Cargo 1.100.1, Node 24.24.0, npm 11.21.3 and VS Code 1.149.0. All test children used local fixture code in disposable profiles and homes. No AI subscription, external provider, hosted runner or paid service was used.

| Check | Observed result |
| --- | --- |
| `npm run check:foundation` | Passed on the final tree: formatting, warnings-as-errors Clippy, 49 Rust tests (10 IPC, 17 store, 8 fixture process, 4 runtime, 1 provider, 5 wire, 4 domain), one store doctest, docs covering 39 documents and 285 local links, no generated drift, strict TypeScript, 14 Node tests and byte-exact fixture replay. |
| `npm run test:host` (restricted) | VS Code opened an untrusted workspace. Only the static help page rendered, no pairing file was written and no `.branchraft-*` home was created. |
| `npm run test:host` (memory harness) | Disposable profile with two interactive fixtures and one managed job: live terminal typing, rename, pin, filter and clear, window reload with the two workers still running and no duplicate tabs, resume, keyboard navigation with type-ahead, stale-row rejection, 18 theme, density and width combinations with exact 26 and 44 px rows, middle-click tab close detaching without stopping the worker, explicit stops, a long fixture name fully readable at 180 px, daemon shutdown showing the retry notice and restoring the same three runs without another launch, and a synthetic hold projection that exposed no approval control. |
| Captures | 28 screenshots under the disposable test root: `restricted`, `empty`, `first`, `managed`, `two`, `reload`, `restored`, `disconnected`, `long-name`, `synthetic-hold` and all 18 theme-density-width combinations. |

## Acceptance evidence

- **T08** · The keyboard walkthrough used one Tab stop with Home, End, arrow and letter type-ahead navigation, F2 rename, Shift+F10 menus and Escape. Selection stayed stable across redraws. Compact rows measured 26 px and comfortable rows 44 px at 180, 240 and 360 px with no horizontal overflow. Default Dark, Light Modern and Dark High Contrast themes applied their theme classes. The empty state offers fixture start and new-agent actions.
- **T09** · The real VS Code host launched fixture binaries in native editor tabs. A stale page message produced no action. Reload while two interactive workers ran restored the sidebar from the snapshot with one tab per run and the finished managed record intact. Pin, rename, filter, stop and resume worked through native quick picks. Restricted Mode showed help with no process. Middle-click close detached the terminal while the worker kept running; only the explicit stop ended it.
- **T16 webview cases** · The panel serves `default-src 'none'` with nonce-bound styles and scripts and no command URIs. The message validator rejects a stale page, stale generation, invisible target, stale revision, unknown action and path, shell or approval payloads. The bundled script contains no `innerHTML`, `eval` or terminal `sendText`. A synthetic held projection posted from the page context rendered read-only with no Approve action.

## Review boundaries

Only the trusted local fixture runs. The disposable test profile lacks a working OS keyring, so the reload harness keeps its random fixture credential in process memory and repopulates SecretStorage on reload; no production fallback and no test code ships in the bundle. Managed output is synthetic and never verification or approval evidence. Closing a tab detaches the viewer and input is never replayed. Live providers, worktrees, plans and routing are BR-06 through BR-10. The same-user trust limitation in [security](../SECURITY.md) still applies.

Reproduce with `npm run check:foundation` and `npm run test:host` from a warm checkout, then inspect [the walkthrough](../tests/host/walkthrough.mjs) and [host checks](../tests/host/core.test.mjs). The walking-skeleton integration into main remains pending. No independent sign-off is recorded here.
