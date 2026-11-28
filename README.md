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
├── template/                the motion-graphics engine (Rust; edit scenes → render new clips)
│   ├── src/scenes/podman.rs all 30 Podman-video scenes, as examples
│   ├── src/scenes/kit.rs    the background scenes
│   ├── src/helpers.rs       txt, node, arrow, codebox, chip, icon, … (the building blocks)
│   ├── src/                 renderer: text layout, sprites, animation, ffmpeg output
│   ├── Cargo.toml
│   └── fonts/               Inter + JetBrains Mono (SIL Open Font License, free to use; embedded in the binary)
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

A single Rust program draws every frame itself (no browser, no Node) and streams it to ffmpeg.

One-time setup (in `template/`), needs [Rust](https://rustup.rs) and ffmpeg on your PATH:

```bash
cargo build --release          # the binary is target/release/motion
```

Render:

```bash
cargo run --release -- stills all --png-still   # quick PNG preview of every scene (end state), < 1 s
cargo run --release -- stills 15_ --at 6        # PNG of one scene at t = 6 s (check a reveal mid-way)
cargo run --release -- out 05_ --4k             # one scene, 4K
cargo run --release -- out 05_,15_              # several scenes (comma-separated name prefixes)
cargo run --release -- out all                  # everything, 1080p
cargo run --release -- --list                   # scene names and durations
```

Existing `.mp4` files are skipped; delete one to re-render it. `--jobs N` limits CPU threads.

**How scenes work.** Scenes live in `src/scenes/podman.rs` (one file per video is a good habit; register new files in `src/scenes/mod.rs`). Each is `r.add("name", seconds, elements)`, built from small helpers in `src/helpers.rs` and joined with `+`:

```rust
r.add("26_ch5_linger", 10,
    label("05 · QUADLETS")
        + title("Last step", o().y(100).size(88))
        + codebox(260, 300, 1400, 160, r#"<span class="g">$</span>&nbsp;<span class="w">loginctl enable-linger $USER</span>"#, o().size(66).at(0.8).wipe().dur(1.2).color(G))
        + icon(Check, 260, 600, 72, o().at(2.4).pop())
        + txt(365, 600, "Your user services start at boot", o().size(58).weight(800).at(2.4).left()),
);
```

| Helper | What it draws |
|---|---|
| `title(text, o)` · `txt(x, y, text, o().size(..).color(..).mono().at(..))` | headlines and text |
| `node(x, y, w, h, title, subtitle, color, o)` | the rounded boxes in the diagrams |
| `arrow(x1, y1, x2, y2, o)` · `arrow_pts(&[[x, y], …], o)` | arrows that draw themselves |
| `codebox(x, y, w, h, markup, o().wipe())` | terminal / code lines |
| `chip(...)` · `icon(Check \| Cross \| Warn, ...)` · `num(...)` | badges, ✓ / ✗ / ⚠ icons, numbered circles |
| `card(...)` · `div(...)` · `bar(...)` · `strike(...)` · `window_card(...)` | panels, boxes, progress bars, strike-throughs, a code window |
| `chapter_card(n, title, subtitle)` | the chapter title cards |

Text accepts the same small markup as before: `<span class="g">green</span>` (classes `g o b w gr mono`), `<br>`, `&nbsp;`, `&gt;`, and inline `style="font-size:36px"`. Colors are `G O B W GR LINE` (see `src/theme.rs` and BRAND.md).

`.at(2.4)` means "appear 2.4 s into the clip". Match it to when your narration says that word. Animations: `.up()` (default), `.left()`, `.pop()`, `.fade()`, `.wipe()` (typing effect); arrows draw themselves; `.out(t)` fades out at `t`.

**Fastest way to make new clips:** open this folder in Claude Code and say *"In template/src/scenes, make a scene like 15_ch3_volume-permissions but for [topic]; time the reveals to this narration: …; render stills, then 4K."*

## Licenses

- **Fonts:** Inter and JetBrains Mono, SIL Open Font License 1.1 (in `template/fonts/`). Free for commercial video.
- **Everything else** was made for CodeOps HQ. Use it however you like.
