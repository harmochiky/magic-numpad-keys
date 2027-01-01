#!/usr/bin/env bash
# Gets what the build needs: the Windows linker (llvm-mingw, about 620 MB unpacked) in local/, which
# Git ignores. Rust itself comes from https://rustup.rs and picks its version from rust-toolchain.toml.
# Safe to run again. Nothing outside this folder is changed.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

version=20261215
name=llvm-mingw-$version-ucrt-ubuntu-22.04-x86_64
sum=7f4e94c4c3a22644d55d161c15c3c0cb4aae2373a83af87e460bb8c0af7058be
file=local/$name.tar.xz

PATH=$PATH:$HOME/.cargo/bin
command -v cargo >/dev/null || { echo "setup-toolchain: install Rust first, see https://rustup.rs" >&2; exit 1; }
if [[ -x local/llvm-mingw/bin/x86_64-w64-mingw32-clang ]]; then echo "setup-toolchain: already there"; exit 0; fi

mkdir -p local
curl -fL --proto '=https' -o "$file" "https://github.com/mstorsjo/llvm-mingw/releases/download/$version/$name.tar.xz"
echo "$sum  $file" | sha256sum -c - >/dev/null || { echo "setup-toolchain: $file is damaged, run this again" >&2; exit 1; }
tar -xJf "$file" -C local
mv -- "local/$name" local/llvm-mingw
echo "setup-toolchain: ready. $file is no longer needed."
