# Background and recording frame

Ready-made files in [`backgrounds/`](../backgrounds). You need nothing installed to use them in an
editor; `frame-recording.sh` needs ffmpeg.

| File | Size | Use |
|---|---|---|
| `codeops-bg-loop-4k.mp4` | 3840×2160, 16 s | animated background (navy gradient, drifting grid, green glow), seamless loop |
| `codeops-bg-loop-1080p.mp4` | 1920×1080, 16 s | same, 1080p |
| `codeops-bg-still-4k.png` | 3840×2160 | still version: thumbnails, slides, end screens |
| `codeops-bg-frame-loop-4k.mp4` | 3840×2160, 16 s | background + rounded frame with shadow, for screen recordings |
| `codeops-bg-frame-loop-1080p.mp4` | 1920×1080, 16 s | same, 1080p |
| `codeops-bg-frame-still-4k.png` | 3840×2160 | still version of the frame |
| `codeops-recording-mask-4k.png` | 3120×1755 | rounded-corner mask for the recording |
| `codeops-recording-mask-1080p.png` | 1560×878 | same, 1080p |

The loops are rendered by `motion` from [template/scenes/kit.yaml](../template/scenes/kit.yaml)
(scenes `BG_clean`, `BG_recording_frame` and `BG_recording_frame_labeled`). To re-render or restyle
them, for example after changing colors:

```bash
cd template
motion render scenes/kit.yaml out          # 1080p
motion render scenes/kit.yaml out --4k     # 4K
```

## Use the background in an editor

- Put `codeops-bg-loop-4k.mp4` on the lowest video track and loop it. The loop is seamless: it
  repeats every 16 s without a visible jump.
- Put text, logos, footage or transparent `motion` overlays (`--transparent`) above it.
- Use `codeops-bg-still-4k.png` wherever a still image is enough.

## Put a screen recording in the frame

`frame-recording.sh` scales a screen recording into the rounded frame over the animated background,
in one command:

```bash
./frame-recording.sh my-recording.mp4 my-recording-framed.mp4       # whole clip, 4K
./frame-recording.sh my-recording.mp4 cut.mp4 24.6 4.7              # 4.7 s starting at 24.6 s
./frame-recording.sh my-recording.mp4 cut-1080.mp4 0 10 1080        # 1080p output
```

Arguments: `<input> <output> [start_seconds] [duration_seconds] [4k|1080]`. Variable-frame-rate
recordings (the default for most screen recorders) are converted to a constant 30 fps. The PR-1 to
PR-4 inserts in the Podman video's partner segment were made this way.

### Doing it by hand in an editor

1. Put `codeops-bg-frame-loop-4k.mp4` on the lowest track.
2. Scale your recording to **3120×1755** and place it at **x = 360, y = 260** (1080p: 1560×878 at
   x = 180, y = 130).
3. Use `codeops-recording-mask-4k.png` as a track matte (luma) for the rounded corners.

## Blur something private first

To hide a token, an e-mail address or a repository URL, blur a `w×h` box at `x,y` of the original
recording from second `T` onward before framing it:

```bash
ffmpeg -i in.mp4 -filter_complex \
  "[0:v]split[a][b];[b]crop=800:120:1430:1615,boxblur=22:3[bl];[a][bl]overlay=1430:1615:enable='gte(t,26.9)'" \
  -c:a copy blurred.mp4
```

Here the box is 800×120 at (1430, 1615) and the blur starts at 26.9 s.
