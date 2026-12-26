#!/bin/bash
# test-plugins.sh: runs every plugin in dist/plugins against a made-up Discord. Never touches the real one.
# ONLY=last runs just the newest plugins and ONLY=apps the two newest parts, which is much quicker while you work on one.
source "$(dirname "$0")/env.sh"
cd "$ROOT" || exit 1
export CARGO_TARGET_DIR="$BUILD/harness"
cargo build -q --manifest-path harness/Cargo.toml --config "patch.crates-io.wasmtime-internal-fiber.path='$ROOT/tools/fiber'" --bin features || exit 1
"$BUILD/harness/debug/features.exe" "${PLUGINS:-dist/plugins}" "$BUILD/preview/features"
