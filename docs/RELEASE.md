# Local macOS extension package

The local package targets Apple silicon macOS and uses the installed VS Code command-line installer. Build from a clean committed checkout with the [pinned tools and populated caches](FOUNDATION.md). The package command needs no model account, hosted runner, marketplace token or new dependency.

~~~sh
npm run package:local
~~~

The [script](../scripts/package/local.sh) archives the committed source into a temporary directory and builds under macOS network denial. Its only socket allowance is the temporary Unix socket directory for the fixture daemon. It clears inherited credentials, runs npm with lifecycle scripts disabled, builds release binaries with private source paths remapped, and bundles the host and panel with esbuild. It requires VS Code at its standard macOS application path. No graphical window is opened by packaging.

The output goes to a new directory under `dist/release/<commit>`. It contains a local VSIX, a release manifest, install and storage evidence, a performance sample, and SHA-256 checksums. Repeated packaging creates another directory rather than overwriting existing artifacts. The command never publishes a package or changes the developer’s installed extensions.

## Package contents

The [fixed payload list](../scripts/package/build.py) includes the extension manifest, original icon, host and panel bundles, CSS, and four matching executables. These are `branchraft`, `branchraftd`, `branchraft-fixture-cli` and `branchraft-mcp`. The extension host embeds each executable’s fingerprint. All four are checked for arm64 architecture, valid local code signatures and byte identity with the fresh release build.

The manifest records the exact source commit, wire and SQLite versions, lockfile and schema digests, toolchain versions, file checksums and package checksum. Third-party license texts come from the pinned Cargo cache and bundled JavaScript packages. Rust standard-library notices are included separately. The local ZIP writer uses Python’s standard library and a fixed VSIX manifest, so packaging adds no tool download or npm dependency. The package scanner rejects private source paths and common credential markers. This is a defense against accidental inclusion and does not certify arbitrary files for sharing.

## Verification

[The installer test](../tests/release/install.py) creates a temporary user-data directory and extension directory. It checks an empty profile, installs the package, compares every installed payload file with the manifest, installs a synthetic patch version, then forcibly reinstalls the original package. It checks the listed version after each step. The synthetic patch is deleted before artifacts leave the temporary build directory.

[The runtime sample](../tests/release/profile.py) launches the installed daemon and CLI with an empty account environment. Four interactive fixture sessions run concurrently. Small bounded input frames produce 14,660 bytes of input across the sessions. The sample measures snapshots, attach, input with echo and detach/reconnect. It verifies exactly four run records after daemon shutdown and restart. The JSON records observed latencies and counts without terminal transcripts, credentials or absolute paths. It is one machine’s sample, with no universal latency claim.

[The storage check](../tests/release/storage.py) runs the release-profile backup and restore cases in the same source snapshot. It also tests missing and corrupt proof data and verifies migration rollback preserves the original database and a usable backup. Names and pass counts are recorded. Run the [full acceptance suite](TESTING.md) separately to cover the editor, coordination, behavioral gates and promotion.

## Installation and rollback

Inspect the checksum file and manifest before using the VSIX. A local manual installation is available through VS Code’s **Extensions → Install from VSIX**. The package command has already exercised installation in its temporary profile. Installing into a regular profile remains a separate owner action.

Retain the previous compatible VSIX and a verified database backup. Stop all active runs before a package change. A synthetic version replacement validates the installer’s local replacement behavior. It does not prove compatibility between arbitrary application versions or support downgrading a newer database. Restore into a fresh private home using a build that understands the backup’s schema, preserve the original state, and inspect recovery before admitting work. [The store guide](STORE.md) describes verified backups and restoration.

The package contains fixture functionality and local-only provider adapters. Live provider accounts, non-macOS support, marketplace publication, notarization and general untrusted-code isolation remain outside this release validation. The integrated editor walkthrough is a separate test with its own evidence. Packaging does not activate the extension or measure editor rendering.
