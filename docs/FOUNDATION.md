# BR-01 developer guide

This is a working protocol exercise. The fixture is an in-memory peer for a single synthetic principal in project `p1`. It never launches a model, modifies the user's repository or listens on a socket. A protocol acceptance record means the fixture admitted a request. It says nothing about a real process or a merge.

## Tools and cache setup

The tested target is macOS arm64. Install or select Git, Apple command line developer tools, Rust via rustup, and Node.js via a version manager or verified release archive. The host extension will initially target VS Code `^1.105.0` using only its public APIs. The reference Mac has VS Code 1.149.0. No editor or provider is required at this stage. Verify that the exact Node and Rust patches in [.nvmrc](../.nvmrc) and [rust-toolchain.toml](../rust-toolchain.toml) are active.

The first setup uses free downloads. Run from the repository root. Review any changes to the lockfiles and build dependencies before fetching. If using nvm, `nvm install` reads the Node pin. If the Rust pin is missing, select it with `rustup toolchain install 1.100.1 --profile minimal --component rustfmt,clippy`. System-wide installation is unnecessary.

~~~sh
git --version
rustc -V
cargo -V
node -v
npm -v
cargo fetch --locked
npm ci --ignore-scripts --no-audit --no-fund
~~~

Cache the toolchains, Cargo registry and npm cache for the current user and platform. Keep them outside Git. A second checkout on the same machine can run `npm ci --offline --ignore-scripts --no-audit --no-fund`. Omit live provider credentials. Do not add them to an environment file for this project.

## Reproduce the gate

~~~sh
npm run check:foundation
bash scripts/check-offline-macos.sh
~~~

The first command runs formatting, warnings-as-errors Clippy, locked offline Rust tests, documentation and schema drift checks, strict TS type checking, Node tests and an exact comparison of fixture output. It calls the fixture in an isolated temporary home with no credentials or providers on its search path. Dependency managers are put in offline mode. This command alone does not enforce OS network denial.

The second command needs a clean, committed Git checkout and macOS `sandbox-exec`. It creates a disposable local clone of HEAD, denies network access except for Unix sockets under the disposable IPC test directory, installs from the warm caches, reruns the gate, regenerates both outputs twice and requires a clean tree after each pass. It fails rather than silently using the network. Other platforms need equivalent external isolation before claiming T01.

To see the fixture without npm's banner, run the following.

~~~sh
npm run --silent fixture
npm run --silent fixture -- --serve < fixtures/protocol/requests.jsonl
~~~

The first command prints one usage event whose cursor exceeds JavaScript's safe integer range. The second reads LF-delimited requests. Compare stdout with [the expected replies](../fixtures/protocol/responses.jsonl). The sample launches nothing. A repeated launch returns the same run ID, even though the request ID changed. The final snapshot still has just one run.

## Version-one contract

[Wire source](../crates/wire/src/types.rs) → [generated schema](../protocol/v1.schema.json) → [generated client types](../protocol/src/v1.generated.ts). [The decoder](../protocol/src/codec.ts) validates against the packaged schema. Do not use raw TypeScript casts as a wire boundary. The generated types describe structure. Rust newtypes and the decoder enforce input restrictions. The broader [protocol design](PROTOCOL.md) describes later methods.

- IDs are opaque. They use 1–64 ASCII letters, digits, dashes or underscores and must start with an alphanumeric character. Project, plan, agent, task, run, candidate, request, usage and retry IDs are distinct Rust types.
- Revisions and attempt generations are positive u32 integers. Cursor, token counts and nonnegative micro-units use canonical decimal strings limited to 19 digits, including zero and excluding leading zeros. One major currency unit is one million micro-units. Currency format is three uppercase ASCII letters. Currency support is a later policy check.
- Usage can be absent or unknown. A present cost requires amount, currency, basis and source ID. `confirmed` denotes a sourced charge. The fixture's synthetic receipt is never real billing evidence.
- Accept one UTF-8 LF-terminated record up to 1 MiB including LF. Reject missing delimiters, duplicate keys including escaped equivalents, unknown fields and methods, incompatible envelopes and invalid numeric representations. The JSON Schema operates on parsed values. The codecs separately validate framing and duplicate keys.
- The fixture recognizes `hello` with literal `fixture-only` and versions including 1, then `project.snapshot`, `task.submit` and `run.start`. Its synthetic approval is plan `pl1` at revision 3 and task `t1`. Admission queues revision 4 and assigns revision 5 to agent `a1`. The paired task and run update travels in one event so subscribers can reconstruct the same state as the snapshot.
- A successful mutation key is held in memory for this one principal and project. The request ID is excluded from the equality check. A different body with that key returns `key_conflict`. Errors are not journaled. Restart clears all state. The fixture has no real authentication or durable cursor recovery.

## Transition authority

[Lifecycle source](../crates/domain/src/lifecycle.rs) is the executable transition table. This is a necessary predicate. It cannot establish identity, scope, a stopped writer or valid evidence by itself. The authenticated host must derive authority and enforce those conditions.

| Authority | Permitted responsibility |
| --- | --- |
| Human | Approve a draft or eligible candidate, reject an eligible candidate, cancel open work, request stop. |
| Scheduler | Queue approved or blocked tasks, assign, initiate checking, hold or terminate tasks and request stops. |
| Runtime | Start, run, wait, stop, fail or interrupt workers. |
| Verifier | Move checked tasks to review, assess candidate eligibility or reject inconclusive work. |
| Integrator | Freeze stopped work, start candidate verification, reject a failed build, invalidate stale candidates, promote an approved candidate, then record acceptance. |
| Agent | No direct state changes. Submit requests through the future authorized bridge. |

## Change checklist

1. Update domain types and wire definitions, including schema constraints, together. Keep v1 compatible or introduce a negotiated new major.
2. Add canonical lines and negative examples to [the shared corpus](../fixtures/protocol/requests.jsonl). The generator intentionally fails on schema shapes outside its supported subset.
3. Run `npm run generate`, review both generated diffs, then `npm run check:foundation`. After committing, verify a clean offline checkout. Never edit generated artifacts manually.
4. Run `node scripts/check-docs/index.mjs` directly to validate docs without package installation. It supports repository-style inline links, ATX headings, tilde or backtick code fences, JSON and JSONL examples, and the board dependency graph. External HTTP links are skipped to keep the gate offline.

## Dependency review

The resolved versions and integrity values live in [Cargo.lock](../Cargo.lock) and [package-lock.json](../package-lock.json). Rust crates use the editions and features resolved for the pinned toolchain. No runtime network service or install-time npm script is required.

| Selection | License and purpose | Alternative considered |
| --- | --- | --- |
| serde 1.0.230, serde_json 1.0.157 | MIT or Apache-2.0. Typed JSON, strict record decoding. | Handwritten JSON serialization would duplicate the contract. |
| schemars 1.2.3 | MIT. Derive JSON Schema from the Rust types. | Hand-maintained schema adds a second source to synchronize. |
| TypeScript 6.0.3 | Apache-2.0. Compile-time validation of generated and handwritten client code. | Plain JavaScript alone cannot check typed client examples. |
| Ajv 8.20.0 | MIT. Validate parsed data against a fixed, bundled draft 2020-12 schema in the host. | A handwritten structural validator would duplicate all the schema fields. |

For later milestones see the [store dependencies](STORE.md#dependency-review), [runtime guide](RUNTIME-GUIDE.md) and [daemon dependencies](DAEMON.md#dependency-review).

The original BR-01 Rust transitive dependencies handle parsing, derive macros and compiler compatibility. Their SPDX licenses are MIT, MIT or Apache-2.0, or Unlicense or MIT with Unicode-3.0 also applying to unicode-ident. The inspected build scripts probe the compiler or generate local helpers. The npm tree adds fast-uri under BSD-3-Clause, and fast-deep-equal, json-schema-traverse and require-from-string under MIT. No package lifecycle scripts were enabled. Rerun `cargo metadata --locked --offline --format-version 1` and review lockfile changes when upgrading. Actual release notices are a BR-15 deliverable.
