# Installing and building

- [Download a release](#download-a-release)
- [Install with Cargo](#install-with-cargo)
- [Build from source](#build-from-source)
- [Static Linux binary](#static-linux-binary)
- [Build options](#build-options)
- [Tests and checks](#tests-and-checks)
- [CI and releases](#ci-and-releases)

## Download a release

Prebuilt binaries are attached to each [GitHub release](https://github.com/CodeOpsHQ/motion-kit/releases):

| File | Platform |
|---|---|
| `motion-linux-x86_64` | any x86_64 Linux (fully static, no dependencies) |
| `motion-macos-arm64` | macOS on Apple silicon |
| `motion-windows-x86_64.exe` | Windows 10/11, x86_64 (no DLLs needed) |

Each one is a single file with the fonts and both H.264 encoders built in. On Linux and macOS, make
it executable and put it on your `PATH`:

```bash
chmod +x motion-linux-x86_64
sudo mv motion-linux-x86_64 /usr/local/bin/motion
motion --version
```

On macOS, a downloaded binary may be quarantined. Allow it once with
`xattr -d com.apple.quarantine motion-macos-arm64`.

## Install with Cargo

With [Rust](https://rustup.rs) installed:

```bash
cargo install --git https://github.com/CodeOpsHQ/motion-kit codeops-motion   # latest from GitHub
cargo install --path template                                               # from a clone
```

`motion` ends up in `~/.cargo/bin`. The build compiles x264 and OpenH264, so it also needs the tools
listed below.

## Build from source

Requirements:

| | Linux (Fedora / Debian, Ubuntu) | macOS | Windows |
|---|---|---|---|
| Rust | [rustup](https://rustup.rs) (stable) | rustup | MSYS2 `mingw-w64-x86_64-rust` |
| C/C++ compiler, make | `gcc gcc-c++ make` / `build-essential` | Xcode command line tools | MSYS2 `mingw-w64-x86_64-gcc make` |
| nasm (optional, faster encoders) | `nasm` | not needed on Apple silicon | `mingw-w64-x86_64-nasm` |
| tar + bzip2 | usually present | present | MSYS2 `tar bzip2` |

```bash
git clone https://github.com/CodeOpsHQ/motion-kit
cd motion-kit/template
cargo build --release          # -> target/release/motion
```

The first build compiles x264 (from `vendor/`) and OpenH264, which takes a minute or two. Later
builds reuse them.

## Static Linux binary

`template/build-static.sh` builds a fully static x86_64 binary that runs on any Linux:

```bash
rustup target add x86_64-unknown-linux-musl
sudo dnf install musl-gcc musl-libc-static nasm gcc-c++     # Fedora
sudo apt install musl-tools nasm g++                        # Debian / Ubuntu
./template/build-static.sh     # -> template/target/x86_64-unknown-linux-musl/release/motion
```

OpenH264 is written in C++, and musl has no C++ standard library. The script therefore compiles it
with `g++` against musl's headers (`tools/musl-g++`) without exceptions or RTTI.
`src/cxx_rt.c` supplies the few C++ runtime functions it needs (`operator new/delete` and the
static-initialization guards).

## Build options

| Command | Result |
|---|---|
| `cargo build --release` | both built-in encoders (default) |
| `cargo build --release --no-default-features --features builtin-openh264` | OpenH264 only: no GPL code in the binary |
| `cargo build --release --no-default-features --features builtin-x264` | x264 only |
| `cargo build --release --no-default-features` | no built-in encoder: MP4 needs ffmpeg |

Without `nasm`, x264 is built without assembly; `cargo` prints a warning. It still works, but encodes
about 2× slower.

## Tests and checks

```bash
cd template
cargo test --release      # unit tests: expressions, suggestions, schema up to date, the
                          # three syntaxes agree, help text and `motion elements`
cargo clippy --release --all-targets
```

If you change the scene-file model, regenerate the schema (a test fails until you do):

```bash
cargo run --release -- schema > scene.schema.json
docs/gen-cli.sh template/target/release/motion   # if you changed help text
```

When changing the renderer, also run the golden-still check described in
[architecture.md](architecture.md#regression-check).

## CI and releases

`.github/workflows/release.yml` runs on every push to `main`:

- **Linux:** static musl build with `build-static.sh`, tests, then a smoke test that renders MP4 with
  both built-in encoders and no ffmpeg on `PATH`.
- **macOS (Apple silicon):** build and tests.
- **Windows (MSYS2 MinGW64):** build and tests, with the MinGW runtime linked statically. The job
  fails if the `.exe` depends on any MinGW DLL.

Pushing a version tag creates a GitHub release with the three binaries and the license texts:

```bash
git tag v0.1.0
git push origin v0.1.0
```
