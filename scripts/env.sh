# Sourced by the other scripts. Everything that is built goes under $BUILD, outside of git.
ROOT="$(cygpath -m "$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)")"
BUILD="$(cygpath -m "${LEGALCORD_BUILD:-$ROOT/.build}")"
export RUSTUP_TOOLCHAIN="${LEGALCORD_TOOLCHAIN:-stable-x86_64-pc-windows-gnu}"
export CARGO_TARGET_DIR="$BUILD/target"
# Rust's GNU toolchain has no dlltool of its own, so tools/dlltool stands in for it.
export PATH="$(cygpath -u "$BUILD/dlltool/target/debug"):$PATH"
# The linker that comes with that toolchain mixes up import tables, so lld links.
LINK="-L native=$ROOT/tools/extralibs -C linker=rust-lld -C linker-flavor=ld.lld"
# Built files would otherwise hold the paths of this computer, and with them your Windows user name.
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS
for map in "$(cygpath -w "${CARGO_HOME:-$HOME/.cargo}")=cargo" "$(cygpath -w "$ROOT")=legalcord" "$ROOT=legalcord" "$(cygpath -w "$BUILD")=build" "$BUILD=build"; do
  CARGO_ENCODED_RUSTFLAGS+="${CARGO_ENCODED_RUSTFLAGS:+$'\x1f'}--remap-path-prefix=$map"
done
export CARGO_ENCODED_RUSTFLAGS
