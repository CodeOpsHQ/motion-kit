#!/bin/sh
# Build a fully static Linux binary (runs on any Linux of the same CPU type, nothing else needed):
#   ./build-static.sh   ->  target/<x86_64|aarch64>-unknown-linux-musl/release/motion (host CPU)
# One-time setup:
#   rustup target add x86_64-unknown-linux-musl     (or aarch64-unknown-linux-musl on ARM)
#   Fedora: sudo dnf install musl-gcc musl-libc-static nasm gcc-c++     Debian/Ubuntu: sudo apt install musl-tools nasm g++
set -eu
cd "$(dirname "$0")"
command -v musl-gcc >/dev/null || { echo "musl-gcc not found (see the setup lines at the top of this script)"; exit 1; }
# Target: the host CPU (x86_64 or aarch64), with musl.
case "$(uname -m)" in
  x86_64|amd64) arch=x86_64 ;;
  aarch64|arm64) arch=aarch64 ;;
  *) echo "unsupported CPU $(uname -m) (x86_64 or aarch64)"; exit 1 ;;
esac
target="$arch-unknown-linux-musl"
t=$(echo "$target" | tr - _)
# OpenH264 is C++: compile it with g++ against musl (tools/musl-g++), without exceptions/RTTI and
# without libstdc++ (src/cxx_rt.c provides operator new/delete and the static-init guards).
export "CC_$t=musl-gcc"
export "CXX_$t=$PWD/tools/musl-g++"
export "CXXFLAGS_$t=-fno-exceptions -fno-rtti"
export "CXXSTDLIB_$t="
cargo build --release --target "$target"
bin="target/$target/release/motion"
file "$bin" 2>/dev/null || true
ls -la "$bin"
