#!/bin/bash
# plugins.sh [names]: builds those plugins into dist/plugins, or all of them. JOBS builds that many at a time, 2 unless set.
source "$(dirname "$0")/env.sh"
cd "$ROOT" && cargo build -q --release -p pack && "$CARGO_TARGET_DIR/release/pack.exe" dist/plugins "$@"
