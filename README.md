# CodeOps HQ — Motion Kit

The look from the Podman video, packaged for reuse: an animated background, a frame for screen recordings, and the template that generated every diagram and card.

```
CodeOps-HQ-Motion-Kit/
├── backgrounds/             ready-to-use files (no setup needed)
│   ├── codeops-bg-loop-4k.mp4            animated background, 16 s seamless loop, 3840×2160
│   ├── codeops-bg-loop-1080p.mp4         same, 1920×1080
│   ├── codeops-bg-still-4k.png           still version (thumbnails, slides, end screens)
│   ├── codeops-bg-frame-loop-4k.mp4      background + rounded frame for screen recordings (16 s loop)
│   ├── codeops-bg-frame-loop-1080p.mp4
│   ├── codeops-bg-frame-still-4k.png
│   ├── codeops-recording-mask-4k.png     rounded-corner mask for the recording (3120×1755)
│   └── codeops-recording-mask-1080p.png  (1560×878)
├── frame-recording.sh       puts any screen recording into the frame, one command
├── intro/                   the 4K channel intro: ANY length, 6 swappable sounds (make-intro.sh), loopable pieces, source (see intro/README.md)
├── template/                the motion-graphics renderer (Rust; write a scene file → render clips)
│   ├── scenes/podman.yaml   all 30 Podman-video scenes: the example to copy
│   ├── scenes/kit.yaml      the background loops
│   ├── examples/            the same demo in YAML / TOML / RON, a vertical Shorts example
│   ├── SCENE_GUIDE.md       every element and option; paste it into Claude to write new scenes
│   ├── scene.schema.json    JSON Schema (editor autocomplete + checking)
│   ├── src/                 the renderer (text layout, sprites, animation, encoders)
│   ├── vendor/              x264 source, compiled into the binary (GPL-2.0)
│   └── fonts/               Inter, JetBrains Mono, Liberation Sans (SIL OFL; embedded in the binary)
├── BRAND.md                 colors, fonts, sizes, motion rules
└── README.md
```

---

## 1. Use the background (no setup)

- **In your editor:** put `codeops-bg-loop-4k.mp4` on the lowest track and loop it. The loop is seamless, so it repeats every 16 s with no visible jump. Put text, logos or footage on top.
- **Still image:** `codeops-bg-still-4k.png` for thumbnails, slides, or as an end-screen background.

## 2. Put a screen recording in the frame (one command)

```bash
chmod +x frame-recording.sh
./frame-recording.sh my-recording.mp4 my-recording-framed.mp4              # whole clip, 4K
./frame-recording.sh my-recording.mp4 cut.mp4 24.6 4.7                     # 4.7 s from 24.6 s
./frame-recording.sh my-recording.mp4 cut-1080.mp4 0 10 1080               # 1080p
```

This is exactly how the PR-1 to PR-4 inserts in the partner segment were made.

**Blur something private first** (a token, a repo URL…). Blur a box `w×h` at `x,y` of the original recording, from second `T` onward:

```bash
ffmpeg -i in.mp4 -filter_complex "[0:v]split[a][b];[b]crop=800:120:1430:1615,boxblur=22:3[bl];[a][bl]overlay=1430:1615:enable='gte(t,26.9)'" -c:a copy blurred.mp4
``` If you'd rather do it by hand in your editor: put `codeops-bg-frame-loop-4k.mp4` underneath, scale your recording to **3120×1755**, place it at **x=360, y=260**, and use `codeops-recording-mask-4k.png` as a track matte (rounded corners).

## 3. Make new diagrams and cards (the template)

`motion` is one Rust program that reads a **scene file** and renders it: no browser, no Node, and
no recompiling for new videos. Fonts and an H.264 encoder are built in; ffmpeg is used when it is
installed (and needed only for the transparent `mov` / `webm` formats).

**Install once** (needs [Rust](https://rustup.rs), a C compiler and make; `nasm` makes the built-in
encoder much faster: `sudo dnf install nasm`):

```bash
cargo install --path template          # puts `motion` on your PATH (~/.cargo/bin)
```

**Render:**

```bash
motion render scenes/podman.yaml out              # every scene → out/*.mp4 (1080p)
motion render scenes/podman.yaml out 05_,15_ --4k # two scenes (name prefixes), 3840×2160
motion render scenes/podman.yaml out 05_ --transparent         # no background, alpha → .mov (ProRes 4444)
motion render scenes/podman.yaml out 05_ --format webm --transparent   # VP9 with alpha
motion render scenes/podman.yaml out 05_ --format png          # numbered PNG frames
motion still  scenes/podman.yaml stills           # one PNG per scene (end state), < 1 s
motion still  scenes/podman.yaml stills 15_ --at 6   # PNG at t = 6 s
motion watch  scenes/podman.yaml 15_ --at 6       # re-renders preview/15_….png on every save
motion list   scenes/podman.yaml                  # scenes and lengths
motion check  scenes/podman.yaml                  # validate only
```

Existing outputs are skipped (`--force` re-renders). `--encoder ffmpeg|x264` picks the MP4
encoder (default: ffmpeg if installed, else the built-in x264). `-j N` limits CPU threads.

**Scene files** can be YAML, TOML or RON (by extension); `examples/demo.*` shows the same scenes in
all three. A scene is a name, a length and a list of elements:

```yaml
scenes:
  - name: 26_ch5_linger
    dur: 10
    elements:
      - label: "05 · QUADLETS"
      - title: { text: "Last step", y: 100, size: 88 }
      - codebox: { x: 260, y: 300, w: 1400, h: 160, text: '<span class="g">$</span>&nbsp;<span class="w">loginctl enable-linger $USER</span>', size: 66, in: 0.8, anim: wipe, dur: 1.2, color: g }
      - icon: { kind: check, x: 260, y: 600, size: 72, in: 2.4, anim: pop }
      - text: { x: 365, y: 600, text: "Your user services start at boot", size: 58, weight: 800, in: 2.4, anim: left }
```

| Element | What it draws |
|---|---|
| `title` · `text` · `label` | headlines, text (with `<span class="g">` markup), the top-left section label |
| `node` | the rounded boxes in the diagrams |
| `arrow` (`from`/`to` or `points`) · `line` | arrows and lines that draw themselves |
| `codebox` · `window` | terminal / code lines, a code window with a title bar |
| `chip` · `icon` (check / cross / warn) · `number` | badges, ✓ / ✗ / ⚠ icons, numbered circles |
| `card` · `box` · `bar` · `strike` · `spinner` | panels, generic boxes, growing bars, strike-throughs, a spinner |
| scene-level `chapter: { n, title, sub }` | the chapter title cards |

`in: 2.4` means "appear 2.4 s into the clip": match it to the narration. Animations: `up` (default),
`left`, `pop`, `fade`, `wipe` (typing effect); arrows draw themselves. Any number can use variables
and math: `vars: { x0: 330 }` then `x: "$x0 + 405"`. Settings at the top of a file: `size`
(e.g. `1080x1920` for Shorts), `fps`, `colors` (override or add palette names), `background`
(grid / glow on or off, colors, base gradient or `none`) and `fonts` (your own font files). All of it
is in **[template/SCENE_GUIDE.md](template/SCENE_GUIDE.md)**.

Mistakes are reported with the line and a suggestion, e.g.
`unknown field `colr` … (did you mean `color`?)`. For autocomplete in VS Code, keep the first line
`# yaml-language-server: $schema=../scene.schema.json` (YAML extension) or `#:schema ../scene.schema.json` (TOML, Taplo).

**Fastest way to make new clips:** give Claude `template/SCENE_GUIDE.md` and your narration and ask
for a scene file, e.g. *"Write scenes like 15_ch3_volume-permissions but for [topic]; time the
reveals to this narration: …"*. Then `motion watch` the file while you tweak it.

**Building from source** (`template/`): `cargo build --release` → `target/release/motion`.
`cargo build --release --no-default-features` leaves out the bundled x264 (then MP4 needs ffmpeg).

## Licenses

- **This project** (code, scene files, docs, backgrounds, intro pieces): [MIT](LICENSE).
- **x264** (`template/vendor/`, compiled into `motion` by default): [GPL-2.0-or-later](template/vendor/COPYING).
  A `motion` binary built with it (including the release downloads) is GPL-licensed as a whole;
  the repository is its source. `cargo build --release --no-default-features` gives a binary
  without x264 (MIT + fonts only; MP4 output then needs ffmpeg).
- **Fonts:** Inter, JetBrains Mono and Liberation Sans, SIL Open Font License 1.1 (in `template/fonts/`). Free for commercial video.
- **Your videos** rendered with `motion` are yours; none of these licenses apply to them.
