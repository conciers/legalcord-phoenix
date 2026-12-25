#!/bin/bash
# client.sh check|test|build: the changed Sunbird in client/. Needs Zig 0.17.1: set ZIG_EXE to its zig.exe.
# `build` puts phoenix.dll and its source into dist/. LEGALCORD_VERSION is the version it says it is.
source "$(dirname "$0")/env.sh"
[ -f "$ZIG_EXE" ] || { echo "Set ZIG_EXE to zig.exe from Zig 0.17.1 (docs/BUILDING.md)"; exit 1; }
export ZIG_EXE CARGO_TARGET_DIR="$BUILD/client-target" ZIG_GLOBAL_CACHE_DIR="$BUILD/zig-cache" ZIG_LOCAL_CACHE_DIR="$BUILD/zig-cache"
export CC_x86_64_pc_windows_gnu="$BUILD/zigcc/zigcc.exe" CXX_x86_64_pc_windows_gnu="$BUILD/zigcc/zigcxx.exe" AR_x86_64_pc_windows_gnu="$BUILD/zigcc/zigar.exe"
export SUNBIRD_VERSION="${LEGALCORD_VERSION:-$(date +%Y.%m.%d).0001-legalcord}"
export CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_OPT_LEVEL=2 CARGO_NET_GIT_FETCH_WITH_CLI=true
cd "$ROOT/client" || exit 1
J="-j ${J:-3}"
case $1 in
  check) cargo check --release $J ;;
  test) cargo rustc --lib --profile test $J -p phoenix-runtime-desktop -- $LINK &&
        "$(ls -t "$CARGO_TARGET_DIR"/debug/deps/phoenix_runtime_desktop-*.exe | head -1)" ;;
  build) cargo rustc --release $J -p phoenix-loader --lib -- $LINK &&
        cp "$(ls -t "$CARGO_TARGET_DIR"/release/{,deps/}phoenix.dll 2>/dev/null | head -1)" "$ROOT/dist/phoenix.dll" &&
        tar czf "$ROOT/dist/source.tar.gz" --exclude=target --exclude=node_modules -C "$ROOT" --transform 's,^client,legalcord,' client && ls -la "$ROOT/dist" ;;
  *) sed -n 2,3p "$0"; exit 1 ;;
esac
