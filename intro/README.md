# CodeOps HQ: Channel Intro (any length, 6 sounds)

Your search-bar intro in the motion-kit look: navy grid, green accents, JetBrains Mono, main logo. 4K.

The **build** (search bar → click → ring reveal → logo + tagline) always takes 6.2 s. Then the logo **holds** for as long as you need, so an intro voiceover fits. Then it fades to black.

The video is the same for every sound, so **any sound can go with any length.**

## The 6 sounds

| `--sound` | What it is | Under the hold |
|---|---|---|
| `original` | The sound from your old intro, re-timed to this animation: one beat (0.5 s) is cut so the typing and the big hit land on time | quiet air (the music fades like your old intro) |
| `bright` | The first version: UI blips, sparkle, A-major pad | soft pad |
| `soft` | The second version: subtle, noise-based, low hit | dark drone |
| `cinematic` | **The default.** Trailer hits, a reverse crash into a "braaam" and boom on the logo | dark pad |
| `electronic` | 120 BPM music: builds during the search, drops on the logo | the beat, lowered |
| `lofi` | Chill electric-piano chords, vinyl and typing, then a soft beat on the logo | the beat, lowered |

Loudness and voiceover space:

- Every sound measures about −15 LUFS over the first 7.5 s, so swapping one for another won't jump in volume.
- After the tagline (from 6.3 s), the music drops to about −24 to −27 LUFS, roughly 10 dB under a normal voiceover.

## Make an intro

The intro is built into `motion`, so installing motion is enough:

```bash
motion intro 12.5                            # cinematic (default)  -> CodeOpsHQ-Intro-12.5s-4K-cinematic.mp4
motion intro 12.5 --sound lofi               # any of the 6 sounds
motion intro 12.5 --sound all                # one video per sound, to compare (video is rendered only once)
motion intro 14 my-intro.mp4 --sound original
motion intro 15 --1080                       # 1080p
motion intro 15 --audio-only --sound all     # only the sounds, as 24-bit WAVs
motion intro 45 --no-ending                  # no fade at the end; cut it yourself
motion intro 12.5 --query "Your Channel" --tagline "Your tagline" --logo logo.png
```

With ffmpeg installed the sound is AAC in an `.mp4`; without it, motion's built-in encoder writes
an `.mov` with 24-bit PCM sound. See [docs/intro.md](../docs/intro.md).

### Or with the script

`make-intro.sh` makes the same intro from two pre-rendered pieces of the animation. You only need
ffmpeg (4.4 or newer):

```bash
./make-intro.sh 12.5                         # cinematic (default)  -> CodeOpsHQ-Intro-12.5s-4K-cinematic.mp4
./make-intro.sh 12.5 --sound lofi            # any of the 6 sounds
./make-intro.sh 12.5 --sound all             # one video per sound, to compare (video is encoded only once)
./make-intro.sh 14 my-intro.mp4 --sound original
./make-intro.sh 15 --1080                    # 1080p
./make-intro.sh 15 --audio-only --sound all  # only the sounds, as WAVs (swap them in your editor)
./make-intro.sh 45 --no-ending               # no fade at the end; cut it yourself
```

Each run also writes a `-silent` video. If that silent file already exists, the next run reuses it, so changing the sound takes seconds.

**For a voiceover:** start the VO at about **4.5 s**, just after the logo hit. Make the intro **VO length + 5.5 s**. For example, a 9 s VO needs `motion intro 14.5` (or `./make-intro.sh 14.5`). The minimum length is 7 s.

## Change the sound in your editor

1. Use any intro video, or the `-silent` one, and mute or delete its audio.
2. Drop in the WAV of the sound you want at the same length, e.g. `CodeOpsHQ-Intro-Sound-lofi-12.5s.wav`.
3. Start it at 0 s. It lines up with the animation.

For a custom length cut in the editor, use the 45 s **NoEnding** video and the 45 s NoEnding WAV of your sound:

1. Cut both where you want the intro to end.
2. Add a 0.5 s dip to black.
3. Fade the audio over the last 0.7 s.
4. Put that sound's exit sound (`template/assets/intro/<sound>/exit.flac`) so it ends at the cut.

## How it's built

```
template/src/intro.rs              the animation (motion; a port of the original HTML/JS version)
template/assets/codeops-logo.png   the logo
template/assets/intro/<sound>/     intro_A.flac (all the one-shot sounds) + bed_loop_16s.flac (seamless)
                                   + exit.flac + sound.conf; 24-bit FLAC, embedded in motion
pieces/video/                      intro_build_6.2s_4K.mp4 + hold_loop_16s_4K.mp4 (seamless 16 s loop), for make-intro.sh
source/sound/                      the six sound designs (Python: numpy, scipy, soundfile) + sounds.py, which builds the pieces
```

To re-render the video pieces for `make-intro.sh` (motion renders them):

```bash
motion intro 6.2 pieces/video/intro_build_6.2s_4K.mp4 --no-ending --sound none --crf 14 --force
motion intro 16 pieces/video/hold_loop_16s_4K.mp4 --start 6.2 --no-ending --sound none --crf 14 --force
```

To rebuild the sounds (then rebuild motion so it embeds them):

```bash
cd source
python3 sound/sounds.py pieces ../../template/assets/intro    # all 6, or add names: ... cinematic lofi
```

Loops stay seamless because everything after 6.2 s repeats every 16 s:

- picture: grid 8/16 s, glow 16 s, halo 4 s, cursor 1 s
- sound: 16 s, with notes at 120 BPM (8 bars) or 90 BPM (6 bars)

`sounds.py` checks each loop when it builds it.

**Search text or tagline:** `motion intro --query "…" --tagline "…"`. The typing sounds are timed to 10 and 29 characters, so keep the lengths close or adjust `common_ui()` in `sound/synth.py`.

## Licensing

- Sounds 2–6 are synthesized from scratch: no samples and no licensing, so they're fully yours.
- `original` is the audio from the intro you supplied, so its rights are the same as your old intro's.
- If you'd rather make your own sound with ElevenLabs on your paid plan: lay it over the 12.5 s intro and line up the big moment with **4.25 s**, when the logo appears.
