# CodeOps HQ Motion Kit

**The motion graphics of the CodeOps HQ YouTube channel, as a reusable kit.** Write a scene file, get
broadcast-ready clips: chapter cards, diagrams, terminal boxes, recaps and end screens. All rendered
by one fast native program, with no browser, no Node and no video editor templates.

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
| **[Backgrounds](docs/background-and-frame.md)** | Seamless 16 s animated background loops (4K/1080p), stills, a rounded frame for screen recordings | nothing |
| **[`frame-recording.sh`](docs/background-and-frame.md#put-a-screen-recording-in-the-frame)** | Puts any screen recording into the branded frame, in one command | ffmpeg |
| **[Channel intro](docs/intro.md)** | The 4K search-bar intro: any length, 6 swappable sounds | ffmpeg |
| **[Brand guide](BRAND.md)** | Colors, fonts, sizes and motion rules | – |

## Features

- **Scene files in YAML, TOML or RON.** One file per video and one clip per scene. Variables and
  math in any number (`x: "$x0 + $w / 2"`).
- **16 ready-made elements:** titles, text with color markup, diagram nodes, self-drawing arrows,
  code boxes, code windows, chips, icons, numbered circles, bars, spinners, chapter cards and more.
- **Pixel-matched to the original Chrome-based renders,** so new clips sit seamlessly next to old
  ones.
- **Every output you need:** H.264 MP4, transparent ProRes 4444 `.mov` and VP9 `.webm` overlays, PNG
  sequences, stills, any canvas size (vertical Shorts too), any fps, 4K.
- **Standalone.** Fonts and two H.264 encoders (x264 and Cisco's OpenH264) are compiled in, and
  ffmpeg is used when present. The release binaries are single files for Linux (static), macOS and
  Windows.
- **Fast.** Rendering is parallel and native: the whole 7-minute Podman video (30 scenes, 1080p)
  renders in about 3.5 minutes.
- **Hard to get wrong.** Strict validation with line numbers and "did you mean" suggestions. A
  JSON Schema gives editor autocomplete, and `motion watch` shows a live preview while you edit.
- **Themeable.** Recolor the palette, restyle or remove the background, and bring your own fonts,
  per file.
- **Made for writing with AI.** [`SCENE_GUIDE.md`](template/SCENE_GUIDE.md) is a ready-made prompt
  kit: paste it into Claude with your narration and get a scene file back.

## Install

**Download** the binary for your platform from the
[latest release](https://github.com/CodeOpsHQ/motion-kit/releases). It's a single file with nothing
else to install:

| Platform | File |
|---|---|
| Linux x86_64 (static, any distro) | `motion-linux-x86_64` |
| macOS (Apple silicon) | `motion-macos-arm64` |
| Windows x86_64 | `motion-windows-x86_64.exe` |

```bash
chmod +x motion-linux-x86_64 && sudo mv motion-linux-x86_64 /usr/local/bin/motion
motion --version        # motion 0.1.0 (built-in encoders: x264, openh264)
```

**Or build it** with [Rust](https://rustup.rs), a C/C++ compiler, make and (optionally) nasm:

```bash
cargo install --git https://github.com/CodeOpsHQ/motion-kit codeops-motion
```

See [docs/building.md](docs/building.md) for requirements per OS, the static Linux build and build
options.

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

## Commands

| Command | What it does |
|---|---|
| `motion render <file> <out> [scenes]` | Render scenes to MP4 / MOV / WebM / PNG frames (`--4k`, `--transparent`, `--format`, `--encoder`) |
| `motion still <file> <out> [scenes]` | One PNG per scene (end state, or `--at SECONDS`) |
| `motion watch <file> [scenes]` | Live PNG preview, re-rendered on every save |
| `motion list <file>` | Scenes and their lengths |
| `motion check <file>` | Validate without rendering |
| `motion elements [name]` | Element reference in the terminal |
| `motion schema` | JSON Schema for editor autocomplete |

`motion --help` and `motion help <command>` print the full manual with examples; it is also in
[docs/cli.md](docs/cli.md). Scenes are selected by name prefix: `motion render podman.yaml out 05_,15_`.

## Documentation

| Guide | Contents |
|---|---|
| [Scene files](docs/scene-files.md) | Formats, settings, elements, timing, variables and math, colors, markup, errors, editor setup |
| [Scene guide / prompt kit](template/SCENE_GUIDE.md) | Every element and field, brand rules, complete examples; paste it into Claude |
| [Command-line reference](docs/cli.md) | Every command and option (generated from `--help`) |
| [Outputs and encoders](docs/encoders-and-outputs.md) | Formats, transparency, x264 vs OpenH264 vs ffmpeg, color tags, licensing |
| [Installing and building](docs/building.md) | Releases, Cargo, building per OS, static Linux binary, build options, CI |
| [Background and frame](docs/background-and-frame.md) | Background loops, framing screen recordings, blurring private details |
| [Channel intro](docs/intro.md) | The intro generator and its sounds |
| [How motion works](docs/architecture.md) | Rendering pipeline, Chrome matching, encoders, regression check |
| [Brand guide](BRAND.md) | Colors, fonts, sizes, motion rules |

## Project layout

```
motion-kit/
├── template/                  motion, the renderer (Rust)
│   ├── src/                   renderer, scene-file parser, encoders (overview: docs/architecture.md)
│   ├── scenes/podman.yaml     all 30 scenes of the Podman video: the reference example
│   ├── scenes/kit.yaml        the background loops
│   ├── examples/              hello, the same demo in YAML / TOML / RON, a vertical Short
│   ├── SCENE_GUIDE.md         element reference and prompt kit
│   ├── scene.schema.json      JSON Schema for editors
│   ├── fonts/                 Inter, JetBrains Mono, Liberation Sans (embedded; SIL OFL)
│   ├── vendor/                x264 source (GPL-2.0-or-later), compiled in
│   ├── licenses/              third-party license texts
│   ├── tools/                 golden-still regression check, musl C++ wrapper
│   └── build-static.sh        fully static Linux build
├── backgrounds/               ready-made background loops, stills and masks
├── intro/                     channel intro generator (make-intro.sh), pieces and sources
├── frame-recording.sh         frame a screen recording in one command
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
| Fonts: Inter, JetBrains Mono, Liberation Sans | SIL Open Font License 1.1 ([template/fonts/](template/fonts/)) |

Because x264 is GPL, a `motion` binary built with it (including the release downloads) is
distributed under GPL-2.0-or-later as a whole; this repository is its source. To build without any
GPL code, use `cargo build --release --no-default-features --features builtin-openh264`.
**The videos you render are yours:** none of these licenses apply to them.
