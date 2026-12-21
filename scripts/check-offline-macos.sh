#!/bin/bash
# Test the committed tree, with no node_modules, target directory or real providers.
set -euo pipefail
cd "$(dirname "$0")/.."
if ! test -x /usr/bin/sandbox-exec; then
  echo "This acceptance check needs macOS sandbox-exec. Do not claim network isolation without it." >&2
  exit 1
fi
if [[ -n "$(git status --porcelain)" ]]; then
  echo "Commit or review pending changes before testing a clean snapshot." >&2
  exit 1
fi

tmp="$(mktemp -d /private/tmp/branchraft-check.XXXXXXXX)"
trap 'rm -rf -- "$tmp"' EXIT
base="$(git rev-parse HEAD)"
CARGO_HOME="$(cd "${CARGO_HOME:-$HOME/.cargo}" && pwd)"
RUSTUP_HOME="$(cd "${RUSTUP_HOME:-$HOME/.rustup}" && pwd)"
npm_config_cache="$(npm config get cache)"
mkdir "$tmp/home" "$tmp/ipc"
# No shell profile, injected flags, model credentials, system Git config or network.
# The only exception is AF_UNIX in this disposable IPC test directory.
sandbox-exec -p "(version 1) (allow default) (deny network*)
  (allow network* (local unix-socket (subpath \"$tmp/ipc\")) (remote unix-socket (subpath \"$tmp/ipc\")))" \
  /usr/bin/env -i HOME="$tmp/home" TMPDIR="$tmp" BRANCHRAFT_TEST_ROOT="$tmp/ipc" \
  PATH="$(dirname "$(command -v node)")":"$(dirname "$(command -v cargo)")":/usr/bin:/bin:/usr/sbin:/sbin \
  CARGO_HOME="$CARGO_HOME" RUSTUP_HOME="$RUSTUP_HOME" \
  RUSTUP_AUTO_INSTALL=0 CARGO_NET_OFFLINE=true GIT_CONFIG_NOSYSTEM=1 \
  npm_config_cache="$npm_config_cache" npm_config_offline=true \
  npm_config_audit=false npm_config_fund=false npm_config_update_notifier=false \
  /bin/bash -euo pipefail -c '
    git -c core.hooksPath=/dev/null clone --quiet --no-hardlinks --single-branch --no-tags "$PWD" "$1/checkout"
    cd "$1/checkout"
    test "$(git rev-parse HEAD)" = "$2"
    echo "Testing $2 with network access denied"
    npm ci --ignore-scripts --offline
    cargo fetch --locked --offline
    npm run check:foundation
    for pass in 1 2; do
      npm run generate
      git diff --exit-code -- protocol/
    done
    test -z "$(git status --porcelain)"
    echo "Clean offline build and two clean regenerations passed."
  ' verify "$tmp" "$base"
