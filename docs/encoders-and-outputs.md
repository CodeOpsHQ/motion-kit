# Outputs and encoders

- [Output formats](#output-formats)
- [Transparent overlays](#transparent-overlays)
- [Resolution and frame rate](#resolution-and-frame-rate)
- [H.264 encoders](#h264-encoders)
- [Choosing an encoder](#choosing-an-encoder)
- [Build features](#build-features)
- [Color and compatibility](#color-and-compatibility)
- [Licensing and patents](#licensing-and-patents)

## Output formats

`motion render` writes one file per scene, named after the scene, into the output directory.

| `--format` | What you get | Alpha | Needs ffmpeg |
|---|---|---|---|
| `mp4` (default) | H.264, yuv420p, BT.601 limited range, faststart | no | no (built-in encoders) |
| `mov` | ProRes 4444, for editors (default with `--transparent`) | yes | yes |
| `webm` | VP9 with alpha | yes | yes |
| `png` | numbered PNG frames in `out/<scene>/` | with `--transparent` | no |

`motion still` writes one PNG per scene: its end state, or the moment given by `--at SECONDS`.

Renders are safe to interrupt. Each file is written under a `.part` name and renamed when it is
complete, and existing outputs are skipped unless you pass `--force`.

## Transparent overlays

`--transparent` leaves out the whole background (the base gradient, the grid and the glow) and
keeps the alpha channel. Put the clip on a track above your footage in the editor:

```bash
motion render video.yaml out 05_ --transparent                 # ProRes 4444 .mov
motion render video.yaml out 05_ --format webm --transparent   # VP9 .webm with alpha
motion render video.yaml out 05_ --format png --transparent    # PNG frames with alpha
motion still  video.yaml stills 05_ --transparent              # one transparent PNG
```

Transparent frames are un-premultiplied before encoding, so soft edges and glows blend correctly.
`background: { base: none }` in the scene file has the same effect.

ProRes files are written with a fixed top quality (`prores_ks -q:v 1`). Since v0.4.0 that makes them 3 to
4 times faster, with the same pictures. On a 4-core laptop a 4K frame takes about 0.07 s as MOV (the same
as an MP4), 0.16 s as WebM and 0.03 s as PNG.

## Resolution and frame rate

- The canvas size and fps come from the scene file (`size: 1920x1080`, `fps: 30` by default).
- `--scale N` (1–4) renders at N times the canvas size; `--4k` is `--scale 2`. Text and shapes are
  rendered at the higher resolution; nothing is upscaled.
- The built-in OpenH264 encoder accepts frames up to 3840×2160 (or 2160×3840).

## H.264 encoders

MP4 files can be written by three encoders:

| `--encoder` | What it is | Profile | License | Notes |
|---|---|---|---|---|
| `ffmpeg` | external `ffmpeg` + libx264 | High | (ffmpeg's) | veryfast preset, CRF 18 (17 at 4K) |
| `x264` | x264 compiled into `motion` | High | GPL-2.0-or-later | same settings as the ffmpeg path |
| `openh264` | Cisco OpenH264 compiled into `motion` | Constrained Baseline | BSD-2-Clause | constant QP 20 (19 at 4K) |
| `auto` (default) | ffmpeg if it is installed, otherwise x264, otherwise OpenH264 | | | |

Measured on scenes from the Podman video (1080p, this machine, built with nasm):

| Scene | ffmpeg | x264 (built in) | OpenH264 (built in) |
|---|---|---|---|
| 02 intro (8 s) | 3.5 s · 1.0 MB | 3.4 s · 1.0 MB | 2.9 s · 0.6 MB |
| 05 diagram (28 s) | 11.4 s · 3.1 MB | 11.2 s · 3.1 MB | 10.5 s · 1.4 MB |
| 15 code (58 s) | 26.1 s · 6.0 MB | 24.9 s · 6.0 MB | 21.7 s · 2.7 MB |

The times include rendering, which takes most of it. At these settings both built-in encoders are
visually lossless on this kind of content (flat colors, text, sharp edges): measured against the
original frames, they score within 0.1 dB PSNR of each other.

## Choosing an encoder

- **Just use `auto`.** It picks ffmpeg when it is installed, otherwise a built-in encoder.
- **`x264`** gives the most compatible, highest-quality-per-bit files (High profile, B-frames), and
  matches the ffmpeg output exactly. It's a good choice when you upload masters to YouTube.
- **`openh264`** is BSD-licensed and Constrained Baseline, which every H.264 decoder can play. On
  motion graphics, its files came out smaller.
- **ffmpeg** is required for `mov` and `webm`.

## Build features

Both built-in encoders are Cargo features, on by default:

| Feature | Adds | Build needs |
|---|---|---|
| `builtin-x264` | x264 from `template/vendor/` | C compiler, make, sh, tar; on x86, `nasm` for full speed (ARM needs nothing extra) |
| `builtin-openh264` | OpenH264 via the `openh264` crate | C++ compiler; `nasm` for full speed |

```bash
cargo build --release                                                      # both (default)
cargo build --release --no-default-features --features builtin-openh264    # OpenH264 only: no GPL code
cargo build --release --no-default-features                                # no built-in encoder: MP4 needs ffmpeg
```

`motion --version` shows which encoders a binary contains.

## Sound

Only the intro has sound (`motion intro --sound`). It follows the encoder:

| Encoder | Sound | File |
|---|---|---|
| ffmpeg | AAC 320 kb/s (Opus in WebM, 24-bit PCM in ProRes MOV) | `.mp4` |
| built-in x264 / OpenH264 | 24-bit PCM, lossless (QuickTime `lpcm`) | `.mov` |

A file with sound from a built-in encoder is always a QuickTime `.mov`, because MP4 has no widely
supported uncompressed audio and no good AAC encoder can ship inside a GPL binary. Editors and
YouTube read these `.mov` files directly.

## Quality

`--crf N` sets the H.264 quality in every command: lower is better, and the default is 17 at 4K
and 18 below. It is passed to x264 (built in or through ffmpeg) as its CRF; OpenH264 uses the
quantizer N + 2, which gives about the same quality.

## Color and compatibility

All MP4 outputs are tagged the same way: BT.601 matrix (`bt470bg`), limited (TV) range. That
matches the pixels `motion` produces and the old Chrome-based renders, so colors look the same in
players, editors and on YouTube. Files start at t = 0 and have the `moov` box first (faststart), so
they can be streamed and scrubbed immediately.

## Licensing and patents

- A `motion` binary built with `builtin-x264` (the default, including the release downloads) is
  GPL-3.0-or-later as a whole (x264 is GPL-2.0-or-later; version 3 because of the Apache-2.0 parts).
  See [LICENSE](../LICENSE), [GPL-3.0](../template/licenses/GPL-3.0.txt) and
  [template/vendor/COPYING](../template/vendor/COPYING).
- OpenH264 is BSD-2-Clause ([template/licenses/openh264-BSD-2.txt](../template/licenses/openh264-BSD-2.txt)).
- The videos you render are yours. No encoder license applies to your output.
- H.264 is covered by patents in some countries. Cisco pays the royalties only for its own prebuilt
  OpenH264 binaries, not for OpenH264 compiled from source as `motion` does. The same applies to
  x264 and to most ffmpeg builds. For typical YouTube use this has no practical effect, but check
  for your situation if you distribute software or devices.
