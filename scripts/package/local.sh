#!/bin/bash
# Build only committed inputs, install in a temporary profile and leave local artifacts.
set -euo pipefail
cd "$(dirname "$0")/../.."
if [[ "$(uname -sm)" != "Darwin arm64" || ! -x /usr/bin/sandbox-exec ]]; then
  echo "Local release checks require Apple silicon macOS and sandbox-exec." >&2
  exit 1
fi
if [[ -n "$(git status --porcelain)" ]]; then
  echo "The local package needs a clean committed revision for its manifest." >&2
  exit 1
fi
commit="$(git rev-parse HEAD)"
tmp="$(mktemp -d /private/tmp/br-pkg.XXXXXXXX)"
trap 'rm -rf -- "$tmp"' EXIT
mkdir "$tmp/home" "$tmp/source" "$tmp/work" "$tmp/out"
git archive --format=tar "$commit" | tar -xf - -C "$tmp/source"
rust_dir="${RUSTUP_HOME:-$HOME/.rustup}"
cargo_dir="${CARGO_HOME:-$HOME/.cargo}"
cache="$(npm config get cache)"
/usr/bin/sandbox-exec -p "(version 1) (allow default) (deny network*)
  (allow network* (local unix-socket (subpath \"$tmp/work\")) (remote unix-socket (subpath \"$tmp/work\")))" \
  /usr/bin/env -i HOME="$tmp/home" TMPDIR="$tmp/work" \
  PATH="$(dirname "$(command -v node)")":"$(dirname "$(command -v cargo)")":/usr/bin:/bin:/usr/sbin:/sbin \
  CARGO_HOME="$cargo_dir" RUSTUP_HOME="$rust_dir" CARGO_NET_OFFLINE=true RUSTUP_AUTO_INSTALL=0 \
  npm_config_cache="$cache" npm_config_offline=true npm_config_fund=false npm_config_audit=false \
  npm_config_update_notifier=false GIT_CONFIG_NOSYSTEM=1 BRANCHRAFT_TEST_ROOT="$tmp/work" \
  BR_RELEASE=1 CARGO_PROFILE_RELEASE_STRIP=symbols \
  /bin/bash -euo pipefail -c '
    cd "$1/source"
    export CARGO_ENCODED_RUSTFLAGS="$(printf -- "--remap-path-prefix=%s=/src\\037--remap-path-prefix=%s=/cargo\\037--remap-path-prefix=%s=/rust" "$PWD" "$CARGO_HOME" "$RUSTUP_HOME")"
    npm ci --offline --ignore-scripts
    npm run build:editor
    /usr/bin/python3 -I tests/release/test_package.py
    /usr/bin/env PYTHONDONTWRITEBYTECODE=1 /usr/bin/python3 -I tests/release/storage.py "$1/out/storage.json"
    /usr/bin/python3 -I scripts/package/build.py "$2" "$1/out"
    /usr/bin/python3 -I tests/release/install.py "$1/out" "$1/work"
    /usr/bin/python3 -I tests/release/profile.py "$1/out" "$1/work"
    rm "$1/out/upgrade-fixture.vsix"
    cd "$1/out"
    shasum -a 256 *.vsix *.json > SHA256SUMS
    shasum -a 256 -c SHA256SUMS
  ' package "$tmp" "$commit"
for folder in dist dist/release; do
  if [[ -L "$folder" ]]; then echo "Refusing symlink in release path." >&2; exit 1; fi
  mkdir -p "$folder"
done
out="dist/release/${commit:0:12}"
if [[ -e "$out" || -L "$out" ]]; then
  out="$(mktemp -d "$out.XXXXXXXX")"
else
  mkdir "$out"
fi
cp "$tmp"/out/* "$out"/
echo "Verified local release in $out"
