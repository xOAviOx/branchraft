# Infrastructure and zero-spend development

The required deployment is the developer's existing Mac with local storage. There is no recurring project service bill. This assumes existing hardware, power and connectivity. Initial installation can require free downloads. “Offline” means builds from a populated local cache and deterministic tests with no model, network service or cloud resource required.

## Bill of materials

| Layer | Choice | Why and cost boundary |
| --- | --- | --- |
| Runtime | Stable Rust, Cargo, Tokio, Serde, clap, rusqlite with bundled SQLite | Local binaries, async streams and transactions. No license subscription or DB server. |
| Interactive shell | [portable-pty](https://docs.rs/portable-pty/latest/portable_pty/) and a replaceable [vt100](https://docs.rs/vt100/latest/vt100/) display model | No terminal server. Test interactions before freezing the implementation. |
| IDE | Desktop VS Code, public [extension API](https://code.visualstudio.com/api/references/vscode-api), strict TypeScript, esbuild and small DOM view | The existing editor owns the terminal, keyboard and theme. No hosted UI or second desktop shell. |
| Development | Node.js 24 line for tooling, npm workspaces, Rust edition 2024, Git CLI, macOS command-line developer tools | Pin exact compatible patch versions in BR-01. Node for building is separate from the embedded extension host runtime. |
| Contracts | Serde wire types, schemars, JSON Schema and TS type generation with runtime validation | One reviewed wire source. No hosted schema registry. |
| Storage and retrieval | [SQLite WAL](https://sqlite.org/wal.html), FTS5 with lexical fallback, private files | No hosted DB, vector service or remote indexing. |
| Testing | Cargo tests, Node test runner, fast-check, Playwright for UI fixtures, [VS Code test tooling](https://code.visualstudio.com/api/working-with-extensions/testing-extension) for real editor flows | Test model behavior with local executables and synthetic event streams. No billable inference. |
| Distribution | Local target-specific VSIX built via [vsce](https://code.visualstudio.com/api/working-with-extensions/publishing-extension), checksum manifest, private Git repo | Local install and development builds. No marketplace account, paid signing, domain, hosting, Actions minutes or external telemetry. |

Review exact dependency versions, licenses and compatibility before adding them. Use packaged original artwork. [GitHub Free](https://docs.github.com/en/get-started/learning-about-github/githubs-plans) supports private repositories. No project feature depends on paid GitHub settings. Git hosting is for source exchange only.

### Excluded from the required stack

No cloud VM, SaaS observability, external model evaluation, embedding endpoint, Redis, hosted database, paid container desktop, hosted CI, object storage, Apple developer membership or app store. No API usage as part of build, tests, setup, demonstrations, routing or health checks. Local sandbox infrastructure for general untrusted execution is a separate later decision. Do not assume a container is installed. Restrict automatic checks to trusted fixtures until verified isolation is available.

## Setup and explicit commands

The [foundation setup guide](FOUNDATION.md) lists working BR-01 commands. The [delivery commands](DELIVERY-GUIDE.md) and [local package command](RELEASE.md) implement the BR-13 and BR-15 fixture interfaces.

1. BR-01 records exact tool versions, target architecture and supported VS Code engines. Check `git --version`, `rustc --version`, `cargo --version`, `node --version`, `npm --version` and the actual editor version. Use public APIs present in the declared minimum. Pin Rust via `rust-toolchain.toml` and Node via `.nvmrc`. No modification to system packages without an implementation request.
2. Commit `Cargo.lock` and one npm lockfile. Before cache warming, review new packages, integrity metadata, build scripts and licensing. Fetch using `cargo fetch --locked` and `npm ci --ignore-scripts`. Explicitly allow only audited necessary build steps. Prime the local test editor and browser binaries once. Do not require an online download in the test command.
3. BR-01 introduces `npm run check:docs` and contract checks. BR-13 assembles `npm run check:local` from all applicable checks in [testing](TESTING.md). Use `cargo test --workspace --locked --offline` and a prewarmed npm cache. A missing prerequisite reports its name. Never silently skip a required check or download inside the offline suite.
4. BR-13 adds `npm run demo:fixture` with a temporary home, fake providers, synthetic repository, empty cloud credentials and a launched Extension Development Host. Accept no runtime calls to real providers. Demonstrate this with network disabled.
5. BR-15 adds `npm run package:local` to build, bundle and smoke-install a VSIX for the developer's architecture. Keep a manifest of toolchain, Git revision, schema versions, dependency notices and checksums. Do not commit private artifacts.

## Filesystem and lifecycle

On macOS default to `~/Library/Application Support/Branchraft`, overridable via `BRANCHRAFT_HOME` for tests. Use distinct directories for settings, database, backups, per-project artifacts and managed worktrees. Keep IPC in a short user-owned directory on the same machine. Enforce 0700 directories and 0600 sensitive files. Reject symlinks on private control paths. Scope each test under an isolated temporary root with no production Git configuration or inherited credentials.

The desktop extension packages the daemon for its target architecture under the extension installation, verifies the manifest, then uses a stable private runtime location outside the workspace. Prefer local development builds. No privileged installation or automatic network updater. A version mismatch offers local upgrade instructions. Drain or stop active runs before changing an incompatible daemon. Back up storage first. Keep the previous compatible package. If local execution is blocked by OS policy, report it rather than weakening that policy.

## Operations

`branchraft doctor` checks tool versions, architecture, executable paths, project trust, socket handshake, schema, disk space, stale claims, fixture availability and optional providers without invoking a model. Export a redacted report only on explicit action. Collect local queue depth, process counts, reconnects, failed probes, disk use and elapsed checks. No telemetry upload. Test restore with a new temporary home. A rollback restores a compatible package and a verified copy of the previous DB. Reconcile owned worktrees and Git refs before allowing new writes.
