# Background and recording frame

Ready-made files in [`backgrounds/`](../backgrounds), all rendered by `motion`. You need nothing
installed to use them in an editor. `motion frame` puts a screen recording into the frame in one
command, and needs nothing else either; `frame-recording.sh` does the same with ffmpeg.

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

The loops and stills are rendered by `motion` from
[template/scenes/kit.yaml](../template/scenes/kit.yaml) (scenes `BG_clean`, `BG_recording_frame`
and `BG_recording_frame_labeled`); the masks come from `motion frame --mask`. To re-render or
restyle them, for example after changing colors:

```bash
cd template
motion render scenes/kit.yaml out --1080 --crf 17          # 1080p loops
motion render scenes/kit.yaml out --4k --crf 17            # 4K loops
motion still scenes/kit.yaml stills --4k --at 0            # the stills
motion frame --mask codeops-recording-mask-4k.png          # the masks (add --1080 for 1080p)
```

## Use the background in an editor

- Put `codeops-bg-loop-4k.mp4` on the lowest video track and loop it. The loop is seamless: it
  repeats every 16 s without a visible jump.
- Put text, logos, footage or transparent `motion` overlays (`--transparent`) above it.
- Use `codeops-bg-still-4k.png` wherever a still image is enough.

## Put a screen recording in the frame

`motion frame` scales a screen recording into the rounded frame over the animated background, in
one command:

```bash
motion frame my-recording.mp4 my-recording-framed.mp4           # whole clip, 4K
motion frame my-recording.mp4 cut.mp4 24.6 4.7                  # 4.7 s starting at 24.6 s
motion frame my-recording.mp4 cut-1080.mp4 0 10 --1080          # 1080p output
motion frame my-recording.mkv framed.mp4 --label "DEMO"         # with a small label
```

Arguments: `<input> <output> [start_seconds] [duration_seconds]`. Variable-frame-rate recordings
(the default for most screen recorders) are converted to a constant 30 fps (`--fps` to change it).
The background is rendered live, not read from the loop files, so the result is as sharp as the
rest of motion's output. The recording's own sound is not copied.

The recording is read the same way motion picks encoders: with ffmpeg when it is installed (any
format, including HEVC, VP9, AV1 and MKV), otherwise with the built-in reader, which handles H.264
in `.mp4`/`.mov`, the format OBS, macOS and Windows record in. `--decoder ffmpeg|builtin` forces
one. The output uses the usual `--encoder`, `--format` and `--crf` options.

`frame-recording.sh` does the same with ffmpeg and the files in `backgrounds/`:

```bash
./frame-recording.sh my-recording.mp4 my-recording-framed.mp4       # whole clip, 4K
./frame-recording.sh my-recording.mp4 cut.mp4 24.6 4.7              # 4.7 s starting at 24.6 s
./frame-recording.sh my-recording.mp4 cut-1080.mp4 0 10 1080        # 1080p output
```

The PR-1 to PR-4 inserts in the Podman video's partner segment were made this way.

### Doing it by hand in an editor

1. Put `codeops-bg-frame-loop-4k.mp4` on the lowest track.
2. Scale your recording to **3120×1755** and place it at **x = 360, y = 260** (1080p: 1560×878 at
   x = 180, y = 130).
3. Use `codeops-recording-mask-4k.png` as a track matte (luma) for the rounded corners.

## Show the keys that are pressed

Render the shortcut with a transparent background, and put the clip on the track above the recording:

```yaml
scenes:
  - name: K01_prefix
    dur: 3
    elements:
      - keys: { y: 818, keys: ["Ctrl", "B"], text: "my prefix", in: 0.05 }
```

```bash
motion render keys.yaml out --transparent --4k      # -> out/K01_prefix.mov
```

All options: [Keyboard shortcuts](scene-files.md#keyboard-shortcuts).

## Blur something private first

To hide a token, an e-mail address or a repository URL, blur a `w×h` box at `x,y` of the original
recording from second `T` onward before framing it:

```bash
ffmpeg -i in.mp4 -filter_complex \
  "[0:v]split[a][b];[b]crop=800:120:1430:1615,boxblur=22:3[bl];[a][bl]overlay=1430:1615:enable='gte(t,26.9)'" \
  -c:a copy blurred.mp4
```

Here the box is 800×120 at (1430, 1615) and the blur starts at 26.9 s.
