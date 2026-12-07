#!/usr/bin/env bash
# Build dist/horizon_soundtrack.hmod.
#
# Horizon refuses executable files in a package. NTFS and exFAT drives report
# every file as executable, so this packs a copy with normal permissions.
#
# Needs `cargo horizon-mod`, or its path in HORIZON_MOD_TOOL.
#
# Cargo.lock must use the same versions as the game for every shared package,
# or the launcher refuses the build. `horizon-launcher native-lock` picks the
# newest versions, so to refresh the pins set HORIZON_GAME_LOCK to the game's
# lock file, found after any native mod build at
# <launcher data>/native/prebuilt/<build>/engine/Cargo.lock
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT

(cd "$root" && cp -r --no-preserve=mode horizon-mod.toml Cargo.toml LICENSE README.md icon.png src assets "$stage/")
[ -d "$root/.horizon" ] && cp -r "$root/.horizon" "$stage/"
cd "$stage"

if [ -n "${HORIZON_MOD_TOOL:-}" ]; then
    tool=("$HORIZON_MOD_TOOL" horizon-mod)
else
    tool=(cargo horizon-mod)
fi
if [ -n "${HORIZON_GAME_LOCK:-}" ]; then
    cp --no-preserve=mode "$HORIZON_GAME_LOCK" Cargo.lock
    cargo metadata --format-version 1 >/dev/null
    cp Cargo.lock "$root/Cargo.lock"
else
    cp --no-preserve=mode "$root/Cargo.lock" .
fi
"${tool[@]}" build
mkdir -p "$root/dist"
cp "$stage/target/horizon-mod/horizon_soundtrack.hmod" "$root/dist/"
"${tool[@]}" check "$root/dist/horizon_soundtrack.hmod"
