#!/bin/bash
# Use an isolated source copy and target. Only this test has mock USB symbols.
set -euo pipefail
cd "$(dirname "$0")/.."
base="${CARGO_TARGET_DIR:-$PWD/target}/bridge-test"
mkdir -p "$base"
base="$(cd "$base" && pwd)"
mkdir -p "$base/project"
cp -R Cargo.toml Cargo.lock build.rs native ui src "$base/project/"
cat scripts/bridge/phone.c >> "$base/project/native/mtp.c"
cat scripts/bridge/check.rs >> "$base/project/src/tests.rs"
CARGO_TARGET_DIR="$base/build" cargo test --locked --manifest-path "$base/project/Cargo.toml" native_mtp_bridge_copy
