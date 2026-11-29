# Channel intro

The 4K channel intro (search bar → click → ring reveal → logo and tagline) lives in
[`intro/`](../intro). It can be any length from 7 s up and comes with 6 interchangeable sounds.
It needs only ffmpeg.

```bash
cd intro
./make-intro.sh 12.5                      # cinematic sound (default) -> CodeOpsHQ-Intro-12.5s-4K-cinematic.mp4
./make-intro.sh 12.5 --sound lofi         # original, bright, soft, cinematic, electronic, lofi
./make-intro.sh 12.5 --sound all          # one video per sound, to compare
./make-intro.sh 15 --1080                 # 1080p
./make-intro.sh 15 --audio-only --sound all   # just the sounds, as WAV
```

The full guide covers the sounds, loudness, voiceover space, the loopable pieces and the sources:
**[intro/README.md](../intro/README.md)**.
