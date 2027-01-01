#!/usr/bin/env bash
# Builds and tests magic-numpad-keys from WSL.
# Usage: bash tools/winbuild.sh build|test|check
#   build  compiles build/magic-numpad-keys.exe
#   test   runs the logic tests, here in WSL
#   check  formatting, lints, tests and the build
# Nothing is installed or launched, and Windows isn't touched.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
PATH=$PATH:$HOME/.cargo/bin
target=x86_64-pc-windows-gnullvm

die() { echo "winbuild: $*" >&2; exit 1; }
command -v cargo >/dev/null || die "Rust is missing, see README.md"

run_tests() { cargo test --quiet --lib; }
build() {
  [[ -x local/llvm-mingw/bin/x86_64-w64-mingw32-clang ]] || die "the Windows linker is missing, run make setup"
  cargo build --quiet --release --locked --target "$target"
  mkdir -p build
  cp -- "target/$target/release/magic-numpad-keys.exe" build/
  (cd build && sha256sum -- magic-numpad-keys.exe >SHA256SUMS)
}

mode=${1:-}
case $mode in
  build) build ;;
  test) run_tests ;;
  check)
    cargo fmt --check || die "run cargo fmt"
    cargo clippy --quiet --release --locked --target "$target" -- -D warnings
    run_tests
    build
    ;;
  *) echo "usage: $0 build|test|check" >&2; exit 2 ;;
esac
echo "winbuild: $mode ok"
