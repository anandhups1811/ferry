#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-14.0}"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
target="$CARGO_TARGET_DIR/release"
output="${1:-$PWD/dist}"
app="$output/Ferry.app"
if [[ -e "$app" ]]; then
    printf '%s\n' "There is already a Ferry.app at this destination. Choose another output folder." >&2
    exit 1
fi
cargo test --locked
# Keep local account names and absolute build paths out of release binaries.
# Cargo separates encoded flags with ASCII unit separators, including paths with spaces.
(
    sep=$'\x1f'
    if [[ -z "${CARGO_ENCODED_RUSTFLAGS:-}" && -n "${RUSTFLAGS:-}" ]]; then
        export CARGO_ENCODED_RUSTFLAGS="${RUSTFLAGS// /$sep}"
    fi
    for remap in "$HOME=/home" "${CARGO_HOME:-$HOME/.cargo}=/cargo" "$PWD=/ferry"; do
        export CARGO_ENCODED_RUSTFLAGS="${CARGO_ENCODED_RUSTFLAGS:+$CARGO_ENCODED_RUSTFLAGS$sep}--remap-path-prefix=$remap"
    done
    cargo build --release --locked
)
mkdir -p "$app/Contents/"{MacOS,Resources,Frameworks}
cp "$target/ferry" "$app/Contents/MacOS/Ferry"
cp "$target/Frameworks/libmtp.9.dylib" "$target/Frameworks/libusb-1.0.0.dylib" "$app/Contents/Frameworks/"
cp assets/Info.plist "$app/Contents/"
cp assets/Ferry.icns "$app/Contents/Resources/"
cp -R licenses "$app/Contents/Resources/"
cp LICENSE "$app/Contents/Resources/licenses/Ferry-MIT.txt"
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --deep --strict --verbose=2 "$app"
printf 'Built %s\n' "$app"
