# Channel intro

The 4K channel intro: search bar → click → ring reveal → logo and tagline. It can be any length from
7 s up, and it comes with 6 interchangeable sounds. It is built into `motion`, which holds the
animation, the logo, the fonts and the sounds, so installing motion is all you need.

```bash
motion intro 12.5                        # cinematic sound (default) -> CodeOpsHQ-Intro-12.5s-4K-cinematic.mp4
motion intro 12.5 --sound lofi           # original, bright, soft, cinematic, electronic, lofi
motion intro 12.5 --sound all            # one video per sound; the picture is rendered once
motion intro 15 --1080                   # 1920x1080 instead of 4K
motion intro 15 --audio-only --sound all # just the sounds, as 24-bit WAV
motion intro 45 --no-ending              # no fade at the end; cut it yourself
motion intro 12.5 --transparent --sound none   # alpha overlay (ProRes 4444 .mov, needs ffmpeg)
motion intro --at 5 still.png            # one PNG of the moment at 5 s
```

Every run also writes a `-silent` copy of the video. If that copy already exists it is reused, so
switching the sound takes seconds; `--force` renders it again.

## Sound and encoders

The encoder works the same as in every other motion command (`--encoder`):

| Encoder | Video | Sound | File |
|---|---|---|---|
| ffmpeg (used when installed) | H.264 (libx264) | AAC 320 kb/s | `.mp4` |
| built-in x264 or OpenH264 (no ffmpeg) | H.264 | 24-bit PCM, lossless | `.mov` |

DaVinci Resolve, Premiere, Final Cut and YouTube all read both. The sounds are mixed by motion
itself, exactly as `make-intro.sh` does with ffmpeg: the one-shot part, then the 16 s bed looped,
a quarter-sine fade over the last moments, and the exit sound ending on the last frame. The result
matches the script's to within one step of 24-bit audio.

## Your own text and logo

```bash
motion intro 12.5 --query "Your Channel" --tagline "Your tagline here" --logo logo.png
```

The logo is fitted into the logo area and keeps its aspect ratio; use a PNG with transparency.
The typing sounds are timed to the default query (10 characters) and tagline (29 characters), so
keep your text close to those lengths, or use `--sound none` and add your own sound.

## make-intro.sh

The older script in [`intro/`](../intro) does the same thing with ffmpeg and two pre-rendered 4K
pieces of the animation. It's still there for anyone who prefers it:

```bash
cd intro
./make-intro.sh 12.5 --sound lofi
```

The full guide covers the sounds, loudness, voiceover space, the loopable pieces and how the sounds
are made: **[intro/README.md](../intro/README.md)**.
