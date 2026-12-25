#!/bin/bash
# installer.sh check|test|build: the installer. `build` puts it in dist/.
source "$(dirname "$0")/env.sh"
cd "$ROOT" || exit 1
J="-j ${J:-3}"
case $1 in
  check) cargo check -q $J -p legalcord-installer ;;
  test) CARGO_TARGET_DIR="$BUILD/target-test" CARGO_PROFILE_WINDOW_PANIC=unwind CARGO_PROFILE_WINDOW_OPT_LEVEL=1 \
          cargo rustc -q --profile window $J -p legalcord-installer --bin legalcord-installer -- --test $LINK &&
        "$BUILD/target-test/window/legalcord-installer.exe" ;;
  build) cargo rustc -q --profile window $J -p legalcord-installer --bin legalcord-installer -- $LINK &&
        cp "$CARGO_TARGET_DIR/window/legalcord-installer.exe" "dist/Legalcord Installer.exe" && ls -la dist ;;
  *) sed -n 2p "$0"; exit 1 ;;
esac
