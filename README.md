# CodeOps HQ Motion Kit

**The motion graphics of the CodeOps HQ YouTube channel, as a reusable kit.** Write a scene file, get
broadcast-ready clips: chapter cards, diagrams, terminal boxes, real code that types itself, recaps and
end screens. Make the
channel intro at any length, and put screen recordings into the branded frame. All of it comes from
one fast native program, with no browser, no Node and no video editor templates.

[![build](https://github.com/CodeOpsHQ/motion-kit/actions/workflows/release.yml/badge.svg)](https://github.com/CodeOpsHQ/motion-kit/actions/workflows/release.yml)
[![release](https://img.shields.io/github/v/release/CodeOpsHQ/motion-kit?include_prereleases&label=release)](https://github.com/CodeOpsHQ/motion-kit/releases)
[![license: MIT](https://img.shields.io/badge/license-MIT-3DDC84)](LICENSE)
[![Rust](https://img.shields.io/badge/made_with-Rust-orange)](template/)

![Scenes from the Podman video, rendered by motion](docs/images/hero.webp)

<sub>Four scenes from the Podman video, rendered by `motion` from
[`template/scenes/podman.yaml`](template/scenes/podman.yaml).</sub>

---

## Contents

- [What's in the kit](#whats-in-the-kit)
- [Features](#features)
- [Install](#install)
- [Quick start](#quick-start)
- [Commands](#commands)
- [Documentation](#documentation)
- [Project layout](#project-layout)
- [Contributing](#contributing)
- [License](#license)

## What's in the kit

| | What it is | Needs |
|---|---|---|
| **[`motion`](template/)** | The renderer: scene file in, video clips out | nothing (single binary) |
| **[Channel intro](docs/intro.md)** | `motion intro`: the 4K search-bar intro, any length, 6 built-in sounds | nothing (built into motion) |
| **[Recording frame](docs/background-and-frame.md#put-a-screen-recording-in-the-frame)** | `motion frame`: puts any screen recording into the branded frame, in one command | nothing (built into motion) |
| **[Backgrounds](docs/background-and-frame.md)** | Seamless 16 s animated background loops (4K/1080p), stills, masks: all rendered by motion | nothing |
| **[Scripts](docs/intro.md#make-introsh)** | `make-intro.sh` and `frame-recording.sh`: the same intro and frame using ffmpeg | ffmpeg |
| **[Brand guide](BRAND.md)** | Colors, fonts, sizes and motion rules | – |

## Features

- **Scene files in YAML, TOML or RON.** One file per video and one clip per scene. Variables and
  math in any number (`x: "$x0 + $w / 2"`).
- **20 ready-made elements:** titles, text with color markup, diagram nodes, self-drawing arrows,
  code boxes, code windows, pictures, captions, keyboard keys, chips, icons, numbered circles, bars,
  spinners, chapter cards and more.
- **Real code, typed on screen.** [`code`](docs/scene-files.md#showing-a-file) shows a file in a
  window: 200+ languages, 15 color themes (Tokyo Night, Catppuccin, Dracula, Gruvbox, Nord …), lines
  that are typed letter by letter or line by line, and lines that light up while you explain them.
- **Your pictures.** [`image`](docs/scene-files.md#showing-a-picture) shows screenshots, photos, QR codes
  and logos: PNG, JPG, WebP, and SVG that is sharp at every size. Round corners, borders, shadows, a
  part of a picture, and a warning when one is too small for 4K.
- **Captions.** [`captions`](docs/scene-files.md#captions) shows the words of a voice a few at a time, with
  the spoken one in color, from a word list like the one Whisper writes. It knows where phone apps put
  their buttons and warns when one would cover the words.
- **Keyboard shortcuts.** [`keys`](docs/scene-files.md#keyboard-shortcuts) draws `Ctrl` `B` with a
  text next to it, ready to lay over a screen recording.
- **Pixel-matched to the original Chrome-based renders,** so new clips sit seamlessly next to old
  ones.
- **Every output you need:** H.264 MP4, transparent ProRes 4444 `.mov` and VP9 `.webm` overlays, PNG
  sequences, stills, any canvas size (vertical Shorts too), any fps, 4K.
- **The channel intro and the recording frame built in.** `motion intro 12.5 --sound lofi` makes
  the intro at any length with one of six sounds; `motion frame rec.mp4 out.mp4` frames a screen
  recording. Text, tagline and logo can be swapped.
- **Standalone.** Fonts, the logo, the intro sounds (lossless FLAC), two H.264 encoders (x264 and
  Cisco's OpenH264) and an H.264 decoder are compiled in. Every command uses ffmpeg when it is
  installed and the built-in encoders otherwise. Release builds are single files for Linux (glibc or
  fully static), macOS and Windows, on x86_64 and ARM64. A one-line installer is included.
- **Fast.** Rendering is parallel and native: the whole 7-minute Podman video (30 scenes, 1080p)
  renders in about 3.5 minutes. Transparent overlays are as fast as normal clips.
- **Hard to get wrong.** Strict validation with line numbers and "did you mean" suggestions, and a
  warning for every text that is too long for its place and every picture that is too small. A JSON
  Schema gives editor autocomplete, and `motion watch` shows a live preview while you edit.
- **Themeable.** Recolor the palette, restyle or remove the background, and bring your own fonts,
  per file.
- **Made for writing with AI.** [`SCENE_GUIDE.md`](template/SCENE_GUIDE.md) is a ready-made prompt
  kit: paste it into Claude with your narration and get a scene file back.

## Install

**Linux and macOS:**

```sh
curl -fsSL https://raw.githubusercontent.com/CodeOpsHQ/motion-kit/main/install.sh | sh
```

**Windows** (PowerShell):

```powershell
irm https://raw.githubusercontent.com/CodeOpsHQ/motion-kit/main/install.ps1 | iex
```

The scripts detect your system, download the right build from the
[latest release](https://github.com/CodeOpsHQ/motion-kit/releases), verify its SHA256 checksum and
install it for your user, with tab completion for bash, zsh, fish and PowerShell. No administrator
rights are needed. Then:

```bash
motion --version        # motion 0.4.0 (built-in encoders: x264, openh264)
```

Options: pin a version, choose the folder, or remove motion again:

```sh
curl -fsSL https://raw.githubusercontent.com/CodeOpsHQ/motion-kit/main/install.sh | sh -s -- --version v0.1.0 --dir ~/bin
curl -fsSL https://raw.githubusercontent.com/CodeOpsHQ/motion-kit/main/install.sh | sh -s -- --uninstall
```

**Or download an archive** from the release yourself. Each one contains the single `motion` binary,
a README and the license texts:

| Platform | Archive |
|---|---|
| Linux x86_64 (**default**, glibc 2.35+) | `motion-<version>-x86_64-unknown-linux-gnu.tar.gz` |
| Linux ARM64 (**default**, glibc 2.35+) | `motion-<version>-aarch64-unknown-linux-gnu.tar.gz` |
| Linux x86_64, fully static (Alpine, older distros) | `motion-<version>-x86_64-unknown-linux-musl.tar.gz` |
| Linux ARM64, fully static | `motion-<version>-aarch64-unknown-linux-musl.tar.gz` |
| macOS Apple silicon | `motion-<version>-aarch64-apple-darwin.tar.gz` |
| macOS Intel | `motion-<version>-x86_64-apple-darwin.tar.gz` |
| macOS universal (both in one file) | `motion-<version>-universal-apple-darwin.tar.gz` |
| Windows x86_64 | `motion-<version>-x86_64-pc-windows-gnu.zip` |
| Windows ARM64 | `motion-<version>-aarch64-pc-windows-gnullvm.zip` |

**Or build it** with [Rust](https://rustup.rs), a C/C++ compiler, make and (optionally) nasm:

```bash
cargo install --git https://github.com/CodeOpsHQ/motion-kit codeops-motion
```

See [docs/building.md](docs/building.md) for the installer options, requirements per OS, the static
Linux build and build options.

## Quick start

Save this as `hello.yaml` (it's also in [`template/examples/hello.yaml`](template/examples/hello.yaml)):

```yaml
scenes:
  - name: hello
    dur: 6
    vars: { y: 330, w: 420, h: 170 }
    elements:
      - label: "00 · QUICK START"
      - title: { text: "Scene file → video", size: 88 }
      - node: { x: 160, y: "$y", w: "$w", h: "$h", title: "hello.yaml", sub: "what you write", color: w, in: 0.6 }
      - node: { x: 750, y: "$y", w: "$w", h: "$h", title: "motion", sub: "renders it", color: b, in: 1.6 }
      - node: { x: 1340, y: "$y", w: "$w", h: "$h", title: "hello.mp4", sub: "ready to edit", color: g, in: 2.6, glow: true }
      - arrow: { from: [595, "$y + $h / 2"], to: [735, "$y + $h / 2"], color: b, in: 1.2 }
      - arrow: { from: [1185, "$y + $h / 2"], to: [1325, "$y + $h / 2"], color: g, in: 2.2 }
      - codebox: { x: 360, y: 680, w: 1200, h: 110, text: '<span class="g">$</span>&nbsp;<span class="w">motion render hello.yaml out</span>', size: 44, in: 3.4, anim: wipe }
```

Render it:

```bash
motion render hello.yaml out           # -> out/hello.mp4 (1920x1080, 30 fps, 6 s)
```

![The quick-start scene](docs/images/quickstart.webp)

Each element appears at its `in` time with an entrance animation. The arrows draw themselves, and
the code box types itself out (`anim: wipe`). Change a number, save, and see the result instantly with:

```bash
motion watch hello.yaml --at 6         # re-renders preview/hello.png on every save
```

To show a real file, point `code` at it. This one types two new lines and then marks one of them
([`template/examples/code.yaml`](template/examples/code.yaml)):

```yaml
- code: { x: 360, y: 130, w: 1200, file: files/web.container, in: 0.2, type: [{ lines: "6-7", at: 1.5 }], mark: [{ find: PublishPort, at: 5 }] }
```

![A file in a code window, with one line marked](docs/images/code.webp)

Screenshots, photos and logos are `image` elements
([`template/examples/image.yaml`](template/examples/image.yaml)):

```yaml
- image: { x: 480, y: 260, w: 960, file: screenshot.png, radius: 20, border: { width: 3, color: g }, in: 0.3, anim: pop }
```

## Commands

| Command | What it does |
|---|---|
| `motion render <file> <out> [scenes]` | Render scenes to MP4 / MOV / WebM / PNG frames (`--4k`, `--transparent`, `--format`, `--encoder`) |
| `motion still <file> <out> [scenes]` | One PNG per scene (end state, or `--at SECONDS`) |
| `motion watch <file> [scenes]` | Live PNG preview, re-rendered on every save of the scene file or of a file it shows |
| `motion intro [length] [out]` | The channel intro with sound (`--sound`, `--query`, `--tagline`, `--logo`, `--no-ending`) |
| `motion frame <in> <out> [start] [dur]` | A screen recording in the branded frame (`--decoder`, `--label`, `--mask`) |
| `motion list <file>` | Scenes and their lengths |
| `motion check <file>` | Validate without rendering; warns about text that is too long for its place, pictures that are too small and captions that come too late |
| `motion elements [name]` | Element reference in the terminal |
| `motion schema` | JSON Schema for editor autocomplete |
| `motion completions <shell>` | Tab completion for bash, zsh, fish or PowerShell ([setup](docs/building.md#shell-completions)) |

`motion --help` and `motion help <command>` print the full manual with examples; it is also in
[docs/cli.md](docs/cli.md). Scenes are selected by name prefix: `motion render podman.yaml out 05_,15_`.

Every command that writes video takes the same options: `--4k` / `--1080` / `--scale`, `--format`,
`--transparent`, `--encoder`, `--crf`, `--fps` and `--force`. Encoders are tried in the same order
everywhere: ffmpeg, then the built-in x264, then the built-in OpenH264.

## Documentation

| Guide | Contents |
|---|---|
| [Scene files](docs/scene-files.md) | Formats, settings, elements, showing a file or a picture, captions, keyboard shortcuts, timing, variables and math, colors, markup, errors, editor setup |
| [Scene guide / prompt kit](template/SCENE_GUIDE.md) | Every element and field, brand rules, complete examples; paste it into Claude |
| [Command-line reference](docs/cli.md) | Every command and option (generated from `--help`) |
| [Outputs and encoders](docs/encoders-and-outputs.md) | Formats, transparency, x264 vs OpenH264 vs ffmpeg, color tags, licensing |
| [Installing and building](docs/building.md) | Releases, Cargo, building per OS, static Linux binary, build options, CI |
| [Background and frame](docs/background-and-frame.md) | Background loops, `motion frame` for screen recordings, blurring private details |
| [Channel intro](docs/intro.md) | `motion intro`, the sounds, your own text and logo, make-intro.sh |
| [How motion works](docs/architecture.md) | Rendering pipeline, Chrome matching, encoders, regression check |
| [Brand guide](BRAND.md) | Colors, fonts, sizes, motion rules |
| [Releases](https://github.com/CodeOpsHQ/motion-kit/releases) | What's new in each version |

## Project layout

```
motion-kit/
├── template/                  motion, the renderer (Rust)
│   ├── src/                   renderer, scene-file parser, intro, frame, encoders (overview: docs/architecture.md)
│   ├── assets/                the logo, the intro sounds (FLAC) and the tokyonight colors, embedded in motion
│   ├── scenes/podman.yaml     all 30 scenes of the Podman video: the reference example
│   ├── scenes/kit.yaml        the background loops
│   ├── examples/              hello, typed code, pictures, captions, keyboard keys, a vertical Short, one demo in YAML / TOML / RON
│   ├── SCENE_GUIDE.md         element reference and prompt kit
│   ├── scene.schema.json      JSON Schema for editors
│   ├── fonts/                 Inter, JetBrains Mono, Liberation Sans (embedded; SIL OFL)
│   ├── vendor/                x264 source (GPL-2.0-or-later), compiled in
│   ├── licenses/              third-party license texts
│   ├── tools/                 golden-still regression check, musl C++ wrapper
│   └── build-static.sh        fully static Linux build
├── backgrounds/               ready-made background loops, stills and masks
├── intro/                     make-intro.sh, its video pieces, the sound designs (Python)
├── frame-recording.sh         frame a screen recording with ffmpeg (same as `motion frame`)
├── docs/                      documentation
├── BRAND.md                   visual style guide
└── LICENSE
```

## Contributing

Issues and pull requests are welcome. Before sending a change to the renderer:

```bash
cd template
cargo test --release && cargo clippy --release --all-targets
tools/golden.sh render target/release/motion /tmp/before   # on main
tools/golden.sh render target/release/motion /tmp/after    # with your change
tools/golden.sh compare /tmp/before /tmp/after             # changes to pictures must be intended
```

If you change the scene-file model, regenerate `scene.schema.json` with `motion schema`. If you
change help text, regenerate `docs/cli.md` with `docs/gen-cli.sh`. More in
[docs/building.md](docs/building.md#tests-and-checks).

## License

| Part | License |
|---|---|
| This project: code, scene files, docs, backgrounds, intro | [MIT](LICENSE) |
| x264 (`template/vendor/`, built in by default) | [GPL-2.0-or-later](template/vendor/COPYING) |
| OpenH264 (built in by default) | [BSD-2-Clause](template/licenses/openh264-BSD-2.txt) |
| Language rules and color themes for `code`, from `bat` | [MIT, Apache-2.0, BSD](template/licenses/syntaxes-and-themes.md) |
| The tokyonight theme ([folke/tokyonight.nvim](https://github.com/folke/tokyonight.nvim), changed) | [Apache-2.0](template/licenses/tokyonight-Apache-2.0.txt) |
| Fonts: Inter, JetBrains Mono, Liberation Sans | SIL Open Font License 1.1 ([template/fonts/](template/fonts/)) |

Because x264 is GPL, a `motion` binary built with it (including the release downloads) is
distributed under [GPL-3.0-or-later](template/licenses/GPL-3.0.txt) as a whole (version 3 because of
the Apache-2.0 parts); this repository is its source. To build without any
GPL code, use `cargo build --release --no-default-features --features builtin-openh264`.
**The videos you render are yours:** none of these licenses apply to them.
