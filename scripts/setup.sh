#!/bin/bash
# setup.sh: makes the helper tools once. Needs Rust from rustup, and Git Bash to run in.
set -e
source "$(dirname "$0")/env.sh"
rustc -vV >/dev/null 2>&1 || rustup toolchain install "$RUSTUP_TOOLCHAIN" --profile minimal
rustup target list --installed --toolchain "$RUSTUP_TOOLCHAIN" | grep -q wasm32-unknown-unknown || rustup target add wasm32-unknown-unknown --toolchain "$RUSTUP_TOOLCHAIN"
CARGO_TARGET_DIR="$BUILD/dlltool/target" cargo build -q --manifest-path "$ROOT/tools/dlltool/Cargo.toml"
CARGO_TARGET_DIR="$BUILD/zigcc/target" cargo build -q --release --manifest-path "$ROOT/tools/zigcc/Cargo.toml"
# One program under three names. It looks at its own name to know which tool to be.
for name in zigcc zigcxx zigar; do cp "$BUILD/zigcc/target/release/zigcc.exe" "$BUILD/zigcc/$name.exe"; done
mkdir -p "$ROOT/dist"
echo "Ready. Things get built in $BUILD"
[ -f "$ROOT/dist/phoenix.dll" ] || echo "dist/ is empty: unpack legalcord-dist.zip from the latest release into it (docs/BUILDING.md)"
