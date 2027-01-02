# Installing and building

- [Install script](#install-script)
- [Download a release](#download-a-release)
- [Install with Cargo](#install-with-cargo)
- [Build from source](#build-from-source)
- [Static Linux binary](#static-linux-binary)
- [Build options](#build-options)
- [Tests and checks](#tests-and-checks)
- [CI and releases](#ci-and-releases)

## Install script

The fastest way. The scripts detect the platform, download the matching archive from the release,
verify it against the release's `SHA256SUMS` and install it for the current user.

**Linux / macOS** ([install.sh](../install.sh)):

```sh
curl -fsSL https://raw.githubusercontent.com/CodeOpsHQ/motion-kit/main/install.sh | sh
curl -fsSL https://raw.githubusercontent.com/CodeOpsHQ/motion-kit/main/install.sh | sh -s -- [options]
```

| Option | Environment variable | Default |
|---|---|---|
| `--version v0.1.0` | `MOTION_VERSION` | the latest release |
| `--dir <path>` | `MOTION_INSTALL_DIR` | `~/.local/bin`, or `/usr/local/bin` when run as root |
| `--libc gnu\|musl` | `MOTION_LIBC` | `gnu`; the static `musl` build where glibc is missing or older than 2.35 |
| `--no-completions` | `MOTION_NO_COMPLETIONS=1` | install shell completions ([below](#shell-completions)) |
| `--uninstall` | | removes `motion` from the install directory, and its shell completions |

If the install directory is not on your `PATH`, the script prints the line to add to your shell
profile. On macOS it also clears the download quarantine flag.

**Windows** ([install.ps1](../install.ps1), PowerShell 5.1 or 7):

```powershell
irm https://raw.githubusercontent.com/CodeOpsHQ/motion-kit/main/install.ps1 | iex
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/CodeOpsHQ/motion-kit/main/install.ps1))) -Version v0.1.0
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/CodeOpsHQ/motion-kit/main/install.ps1))) -Uninstall
```

It installs to `%LOCALAPPDATA%\Programs\motion` (change it with `-Dir` or `MOTION_INSTALL_DIR`) and
adds that folder to your user `PATH` (`-NoPath` skips this). It picks the x86_64 or ARM64 build
automatically. Open a new terminal afterwards so the new `PATH` takes effect. It also sets up tab
completion (`-NoCompletions` skips this).

## Shell completions

Tab completes commands, options, scene files, formats, encoders, sounds, element names, and even
the scene names in the file you typed (`motion render podman.yaml out 05<Tab>` →
`05_ch1_who-runs-containers`; comma lists like `05_,15<Tab>` work too). The completion scripts are
tiny: on every Tab they ask motion itself, so they always match the installed version.

The install scripts set them up for every shell they find:

| Shell | Per user | As root |
|---|---|---|
| bash | `~/.local/share/bash-completion/completions/motion` | `/usr/local/share/bash-completion/completions/motion` |
| zsh | `~/.local/share/zsh/site-functions/_motion` | `/usr/local/share/zsh/site-functions/_motion` |
| fish | `~/.config/fish/completions/motion.fish` | `/usr/local/share/fish/vendor_completions.d/motion.fish` |
| PowerShell | `motion-completions.ps1` next to `motion.exe`, loaded by one line in your profile | |

- **bash** loads them through the bash-completion package (installed by default on most Linux
  desktops). Without it, add `eval "$(motion completions bash)"` to `~/.bashrc`.
- **zsh** looks in the folders of `$fpath`. The system folder is usually in it; for the per-user
  one, add this to `~/.zshrc` before `compinit` (the installer reminds you):

  ```zsh
  fpath=(~/.local/share/zsh/site-functions $fpath)
  ```

  Or skip the file and add `source <(motion completions zsh)` after `compinit`.
- **fish** finds them by itself.

To set them up by hand (for example after `cargo install`), `motion completions <shell>` prints
the script; `motion help completions` lists where each one goes. The release archives contain all
four in `completions/`.

## Download a release

Each [GitHub release](https://github.com/CodeOpsHQ/motion-kit/releases) has one archive per platform,
named `motion-<version>-<target>`:

| Target | Platform | Notes |
|---|---|---|
| `x86_64-unknown-linux-gnu` | Linux x86_64 | **default**; needs glibc 2.35+ (Ubuntu 22.04+, Debian 12+, Fedora 36+, RHEL 10) |
| `aarch64-unknown-linux-gnu` | Linux ARM64 | **default**; glibc 2.35+ |
| `x86_64-unknown-linux-musl` | Linux x86_64 | fully static: any distro, Alpine, containers |
| `aarch64-unknown-linux-musl` | Linux ARM64 | fully static |
| `aarch64-apple-darwin` | macOS 11+ on Apple silicon | |
| `x86_64-apple-darwin` | macOS 11+ on Intel | |
| `universal-apple-darwin` | macOS 11+, both CPUs | one file containing both builds |
| `x86_64-pc-windows-gnu` | Windows 10/11 x86_64 | `.zip`; no DLLs needed |
| `aarch64-pc-windows-gnullvm` | Windows 11 on ARM | `.zip`; no DLLs needed |

Each archive contains a folder with the `motion` binary (`motion.exe` on Windows), a short README,
`LICENSE` (MIT), the x264 (GPL) and OpenH264 (BSD) licenses, those of the syntax colors, and the font
licenses (OFL). The fonts
and both encoders are built into the binary. `SHA256SUMS` lists the checksum of every archive.

By hand on Linux or macOS:

```bash
tar xzf motion-v0.1.0-x86_64-unknown-linux-gnu.tar.gz
sudo mv motion-v0.1.0-x86_64-unknown-linux-gnu/motion /usr/local/bin/
motion --version
```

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
| nasm (x86 only: faster x264) | `nasm` | Intel Macs: `brew install nasm` | `mingw-w64-x86_64-nasm` |
| tar + bzip2 | usually present | present | MSYS2 `tar bzip2` |

```bash
git clone https://github.com/CodeOpsHQ/motion-kit
cd motion-kit/template
cargo build --release          # -> target/release/motion
```

The first build compiles x264 (from `vendor/`) and OpenH264, which takes a minute or two. Later
builds reuse them.

## Static Linux binary

`template/build-static.sh` builds a fully static binary for the host CPU (x86_64 or ARM64) that runs
on any Linux:

```bash
rustup target add x86_64-unknown-linux-musl
sudo dnf install musl-gcc musl-libc-static nasm gcc-c++     # Fedora
sudo apt install musl-tools nasm g++                        # Debian / Ubuntu
./template/build-static.sh     # -> template/target/<cpu>-unknown-linux-musl/release/motion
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

On x86/x86_64 without `nasm`, x264 is built without assembly; `cargo` prints a warning. It still works,
but encodes about 2× slower. ARM builds need no extra tool: the C compiler assembles x264's ARM code.

## Binary size

The release profile in `template/Cargo.toml` is set for a small binary with the same speed: fat
LTO, one codegen unit, stripped symbols and `panic = "abort"` (opt-level stays 3). None of these
change the output; the golden stills stay byte-identical. The embedded files are compressed
losslessly: the intro sounds are FLAC (half the size of the WAVs, decoded bit-exact), the fallback
TTF fonts are deflate-compressed at build time and restored byte for byte, and the logo PNG is
recompressed with identical pixels. The language rules and themes for `code` add about 3.5 MB. UPX is not used: it triggers antivirus false positives on
Windows, breaks macOS code signing and slows every start.

## Tests and checks

```bash
cd template
cargo test --release      # unit tests: expressions, suggestions, schema and license texts up to date,
                          # the three syntaxes agree, help text and `motion elements`, text that is
                          # too long, key widths, typing and marks of `code`, languages and colors
                          # pictures: own size, turned photos, color profiles, SVG fonts, broken files
                          # captions: groups, times, words that come too late or are covered by an app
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

`.github/workflows/release.yml` runs on every push and pull request. All builds run on GitHub's own
machines, with no cross-compiling:

| Job | Runner | Build |
|---|---|---|
| `x86_64-unknown-linux-gnu` | ubuntu-22.04 | `cargo build` (glibc 2.35) |
| `aarch64-unknown-linux-gnu` | ubuntu-22.04-arm | `cargo build` (glibc 2.35) |
| `x86_64-unknown-linux-musl` | ubuntu-24.04 | `build-static.sh` |
| `aarch64-unknown-linux-musl` | ubuntu-24.04-arm | `build-static.sh` |
| `aarch64-apple-darwin` | macos-15 | `cargo build`, macOS 11+ |
| `x86_64-apple-darwin` | macos-15-intel | `cargo build` + nasm, macOS 11+ |
| `universal-apple-darwin` | macos-15 | `lipo` of the two macOS builds |
| `x86_64-pc-windows-gnu` | windows-latest | MSYS2 MINGW64 |
| `aarch64-pc-windows-gnullvm` | windows-11-arm | MSYS2 CLANGARM64 |

Every build job:

- runs the tests;
- renders the quick-start scene with both built-in encoders and a still (`tools/ci-smoke.sh`);
- checks library dependencies:
  - static musl binaries;
  - gnu builds use only glibc ≤ 2.35, libstdc++ and libgcc;
  - macOS builds use only system libraries;
  - Windows builds need no MinGW DLLs;
- packages the archive (`tools/package.sh`);
- installs it with the install script, runs it and uninstalls it (`tools/ci-install-test.sh`, or
  `install.ps1` on Windows).

A version tag publishes the release. The tag must match the version in `template/Cargo.toml`.

```bash
git tag v0.1.0
git push origin v0.1.0
```

The release job collects the 9 archives, writes `SHA256SUMS`, attaches `install.sh` and
`install.ps1`, and publishes the release with install instructions. A last job then installs from the
published release with the real one-liners on Ubuntu (x86_64, ARM64), macOS and Windows.
