#!/bin/bash
# client.sh check|test|launcher|build|discord: the changed Sunbird in client/. All but `launcher` need Zig 0.17.1: set ZIG_EXE to its zig.exe.
# `launcher` tests legalcord.exe and puts it into dist/, `build` does phoenix.dll and its source. `discord <Discord.exe>` checks
# that the runtime finds everything it needs in that Discord. LEGALCORD_VERSION is the version it says it is.
source "$(dirname "$0")/env.sh"
[ "$1" = launcher ] || [ -f "$ZIG_EXE" ] || { echo "Set ZIG_EXE to zig.exe from Zig 0.17.1 (docs/BUILDING.md)"; exit 1; }
export ZIG_EXE CARGO_TARGET_DIR="$BUILD/client-target" ZIG_GLOBAL_CACHE_DIR="$BUILD/zig-cache" ZIG_LOCAL_CACHE_DIR="$BUILD/zig-cache"
export CC_x86_64_pc_windows_gnu="$BUILD/zigcc/zigcc.exe" CXX_x86_64_pc_windows_gnu="$BUILD/zigcc/zigcxx.exe" AR_x86_64_pc_windows_gnu="$BUILD/zigcc/zigar.exe"
export SUNBIRD_VERSION="${LEGALCORD_VERSION:-$(date +%Y.%m.%d).0001-legalcord}"
export CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_OPT_LEVEL=2 CARGO_NET_GIT_FETCH_WITH_CLI=true
cd "$ROOT/client" || exit 1
J="-j ${J:-3}"
# Where cargo puts a built file differs between versions.
newest() { find "$CARGO_TARGET_DIR/$1" -name "$2" -printf "%T@ %p\n" | sort -n | tail -1 | cut -d" " -f2-; }
case $1 in
  check) cargo check --release $J ;;
  test) cargo rustc --lib --profile test $J -p phoenix-runtime-desktop -- $LINK &&
        "$(newest debug "phoenix_runtime_desktop-*.exe")" ;;
  launcher) cargo rustc $J -p phoenix-inject --bin phoenix-inject --profile test -- $LINK &&
        "$(newest debug "phoenix_inject-*.exe")" &&
        cargo rustc --release $J -p phoenix-inject --bin phoenix-inject -- $LINK &&
        cp "$CARGO_TARGET_DIR/release/phoenix-inject.exe" "$ROOT/dist/legalcord.exe" ;;
  discord) cargo rustc --release $J -p sigscan --bin sigscan -- $LINK && "$CARGO_TARGET_DIR/release/sigscan.exe" "$2" check ;;
  build) cargo rustc --release $J -p phoenix-loader --lib -- $LINK &&
        cp "$(newest release phoenix.dll)" "$ROOT/dist/phoenix.dll" &&
        tar cz --owner=0 --group=0 --exclude=target --exclude=node_modules -C "$ROOT" --transform 's,^client,legalcord,' client > "$ROOT/dist/source.tar.gz" && ls -la "$ROOT/dist" ;;
  *) sed -n 2,4p "$0"; exit 1 ;;
esac
