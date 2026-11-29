#!/bin/sh
# Build a fully static Linux binary (runs on any x86_64 Linux, no Rust or libraries needed):
#   ./build-static.sh   ->  target/x86_64-unknown-linux-musl/release/motion
# One-time setup:
#   rustup target add x86_64-unknown-linux-musl
#   Fedora: sudo dnf install musl-gcc musl-libc-static nasm gcc-c++     Debian/Ubuntu: sudo apt install musl-tools nasm g++
set -eu
cd "$(dirname "$0")"
command -v musl-gcc >/dev/null || { echo "musl-gcc not found (see the setup lines at the top of this script)"; exit 1; }
# OpenH264 is C++: compile it with g++ against musl (tools/musl-g++), without exceptions/RTTI and
# without libstdc++ (src/cxx_rt.c provides operator new/delete).
export CC_x86_64_unknown_linux_musl=musl-gcc
export CXX_x86_64_unknown_linux_musl="$PWD/tools/musl-g++"
export CXXFLAGS_x86_64_unknown_linux_musl="-fno-exceptions -fno-rtti"
export CXXSTDLIB_x86_64_unknown_linux_musl=""
cargo build --release --target x86_64-unknown-linux-musl
bin=target/x86_64-unknown-linux-musl/release/motion
file "$bin" 2>/dev/null || true
ls -la "$bin"
