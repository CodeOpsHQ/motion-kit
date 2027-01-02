# Command-line reference

`motion` is one program with several commands. This page is the output of `motion --help` and
`motion help <command>` (regenerate it with `docs/gen-cli.sh`).

- [motion](#motion)
- [motion render](#motion-render)
- [motion still](#motion-still)
- [motion watch](#motion-watch)
- [motion intro](#motion-intro)
- [motion frame](#motion-frame)
- [motion list](#motion-list)
- [motion check](#motion-check)
- [motion elements](#motion-elements)
- [motion schema](#motion-schema)
- [motion completions](#motion-completions)

## motion

```text
Render CodeOps HQ motion graphics from scene files (YAML, TOML or RON).

A scene file describes one video: a list of scenes, each with a length and a list of elements
(titles, text, diagram boxes, arrows, real code, pictures, captions, keyboard keys, ...) that appear at
given times. motion renders every scene to its own clip: MP4, transparent MOV/WebM overlays, PNG frames
or stills.

motion also makes the channel intro (`motion intro`, any length, six built-in sounds) and puts
screen recordings into the branded frame (`motion frame`). Fonts, the logo, the sounds and H.264
encoders are built in: installing motion alone is enough. ffmpeg is used when it is installed.

Usage: motion [OPTIONS] <COMMAND>

Commands:
  render       Render scenes to video (MP4, MOV, WebM) or PNG frame sequences
  still        Render one PNG per scene (its end state, or the moment given by --at)
  watch        Re-render PNG previews every time the scene file is saved (Ctrl+C to stop)
  intro        Make the channel intro: search bar, logo and tagline, any length, with one of six sounds
  frame        Put a screen recording into the branded frame (animated background, rounded corners, shadow)
  list         List the scenes in a file with their lengths and the total
  check        Validate a scene file without rendering
  elements     Show the elements a scene can use, or the fields of one element
  completions  Print the shell completion script for bash, zsh, fish or PowerShell
  schema       Print the JSON Schema for scene files (for editor autocomplete and checking)
  help         Print this message or the help of the given subcommand(s)

Options:
  -j, --jobs <N>
          Worker threads for rendering (default: all CPU cores)

  -h, --help
          Print help (see a summary with '-h')

  -V, --version
          Print version

QUICK START:
  motion check  video.yaml                    validate the file (errors show line + suggestion)
  motion list   video.yaml                    scenes and their lengths
  motion watch  video.yaml 05_ --at 6         live PNG preview while you edit
  motion render video.yaml out                every scene -> out/<scene>.mp4 (1920x1080)
  motion render video.yaml out 05_,15_ --4k   two scenes at 3840x2160
  motion render video.yaml out --transparent  overlays with alpha (ProRes 4444 .mov)
  motion elements code                        fields of one element (here: show and type a real file)
  motion intro 12.5 --sound lofi              the channel intro (12.5 s, 4K, with sound)
  motion frame rec.mp4 rec-framed.mp4         a screen recording in the branded frame

SCENE FILES:
  The extension picks the syntax: .yaml/.yml, .toml or .ron (same structure in all three).
  Scenes are selected by name prefix: `05_` matches `05_ch1_who-runs-containers`.
  Any number can be an expression with variables: x: "$x0 + $w / 2".

ENCODERS (every command):
  auto (default) uses ffmpeg if it is installed, otherwise the built-in x264, otherwise the
  built-in OpenH264. MOV and WebM always need ffmpeg. Sound is AAC in .mp4 with ffmpeg, and
  24-bit PCM in .mov with a built-in encoder. See `motion render --help`.

MORE:
  Scene guide:  template/SCENE_GUIDE.md (every element and option)
  Docs:         https://github.com/CodeOpsHQ/motion-kit/tree/main/docs
  Schema:       motion schema > scene.schema.json (editor autocomplete)
```

## motion render

```text
Render scenes to video files, one file per scene, named after the scene.

Existing outputs are skipped (use --force to redo them). Files are written under a temporary
`.part` name and renamed when finished, so an interrupted render never leaves a broken file.

Usage: motion render [OPTIONS] <FILE> <OUT_DIR> [SCENES]

Arguments:
  <FILE>
          Scene file (.yaml, .yml, .toml or .ron)

  <OUT_DIR>
          Output directory (created if missing)

  [SCENES]
          Scene name prefixes, comma-separated (e.g. `05_,15_`), or `all`
          
          [default: all]

Options:
      --scale <N>
          Resolution multiplier: 1 = the canvas size (1920x1080), 2 = double (3840x2160)

      --4k
          3840x2160 (same as `--scale 2`)

      --1080
          1920x1080 (same as `--scale 1`)

      --format <FORMAT>
          Output format [default: mp4, or mov with --transparent]

          Possible values:
          - mp4:  H.264 MP4 (no transparency)
          - mov:  ProRes 4444 MOV with alpha (for editors)
          - webm: VP9 WebM with alpha
          - png:  numbered PNG frames in a folder per scene

      --transparent
          Leave out the background and keep alpha, for overlays in your editor (mov, webm or png)

      --encoder <ENCODER>
          H.264 encoder for MP4: auto = ffmpeg if installed, else built-in x264, else built-in OpenH264

          Possible values:
          - auto:     ffmpeg if it is installed, otherwise the built-in x264, otherwise the built-in OpenH264
          - ffmpeg:   external ffmpeg (libx264, High profile)
          - x264:     the x264 encoder built into this program (High profile, GPL)
          - openh264: the OpenH264 encoder built into this program (Constrained Baseline, BSD-2-Clause)
          
          [default: auto]

      --fps <N>
          Frames per second [default: the scene file's fps; 30 for intro and frame]

      --crf <N>
          H.264 quality, lower = better: x264/ffmpeg CRF (OpenH264: quantizer CRF+2) [default: 17 at 4K, 18 below]

  -f, --force
          Overwrite outputs that already exist

  -j, --jobs <N>
          Worker threads for rendering (default: all CPU cores)

  -h, --help
          Print help (see a summary with '-h')

FORMATS (--format):
  mp4    H.264, yuv420p, BT.601 limited range (default)
  mov    ProRes 4444 with alpha (default with --transparent; needs ffmpeg)
  webm   VP9 with alpha (needs ffmpeg)
  png    numbered PNG frames in out/<scene>/ (with alpha when --transparent)

ENCODERS (--encoder, MP4 only; the same order in every command):
  auto      ffmpeg if installed, else built-in x264, else built-in OpenH264
  ffmpeg    external ffmpeg + libx264, High profile
  x264      built into motion, High profile (GPL-2.0)
  openh264  built into motion, Constrained Baseline (BSD-2-Clause, Cisco); max 3840x2160

EXAMPLES:
  motion render scenes/podman.yaml out
  motion render scenes/podman.yaml out 05_,15_ --4k
  motion render scenes/podman.yaml out 05_ --transparent
  motion render scenes/podman.yaml out 05_ --format webm --transparent
  motion render scenes/podman.yaml out 05_ --format png
  motion render scenes/podman.yaml out --encoder openh264 --force -j 4
```

## motion still

```text
Render one PNG per scene (its end state, or the moment given by --at)

Usage: motion still [OPTIONS] <FILE> <OUT_DIR> [SCENES]

Arguments:
  <FILE>
          Scene file (.yaml, .yml, .toml or .ron)

  <OUT_DIR>
          Output directory (created if missing)

  [SCENES]
          Scene name prefixes, comma-separated (e.g. `05_,15_`), or `all`
          
          [default: all]

Options:
      --scale <N>
          Resolution multiplier: 1 = the canvas size (1920x1080), 2 = double (3840x2160)

      --4k
          3840x2160 (same as `--scale 2`)

      --1080
          1920x1080 (same as `--scale 1`)

      --at <SECONDS>
          Time in seconds to capture [default: the end of each scene]

      --transparent
          Leave out the background: transparent PNG

  -j, --jobs <N>
          Worker threads for rendering (default: all CPU cores)

  -h, --help
          Print help (see a summary with '-h')

EXAMPLES:
  motion still scenes/podman.yaml stills                 end state of every scene
  motion still scenes/podman.yaml stills 15_ --at 6      15_... at t = 6 s
  motion still scenes/podman.yaml stills 15_ --4k        3840x2160
  motion still scenes/podman.yaml stills 15_ --transparent
```

## motion watch

```text
Watch a scene file and re-render PNG previews of the selected scenes every time it is saved, or a file
that one of its `code`, `image` or `captions` elements shows.

Open the PNG in an image viewer that reloads changed files. Errors in the file are printed and
watching continues, so you can fix them and save again.

Usage: motion watch [OPTIONS] <FILE> [SCENES]

Arguments:
  <FILE>
          Scene file (.yaml, .yml, .toml or .ron)

  [SCENES]
          Scene name prefixes, comma-separated (e.g. `05_,15_`), or `all`
          
          [default: all]

Options:
      --at <SECONDS>
          Time in seconds to capture [default: the end of each scene]

  -o, --out <DIR>
          Output directory for the preview PNGs
          
          [default: preview]

      --scale <N>
          Resolution multiplier: 1 = the canvas size (1920x1080), 2 = double (3840x2160)

      --4k
          3840x2160 (same as `--scale 2`)

      --1080
          1920x1080 (same as `--scale 1`)

  -j, --jobs <N>
          Worker threads for rendering (default: all CPU cores)

  -h, --help
          Print help (see a summary with '-h')

EXAMPLES:
  motion watch scenes/podman.yaml 15_ --at 6             preview/15_....png at t = 6 s
  motion watch video.yaml 05_,06_ -o /tmp/preview        several scenes, other folder
  motion watch video.yaml 05_ --scale 2                  4K preview
```

## motion intro

```text
Make the CodeOps HQ channel intro at any length, with one of six built-in sounds.

The build (search bar -> click -> ring reveal -> logo + tagline) takes 6.2 s; then the logo holds
for as long as you need (a seamless 16 s loop), so an intro voiceover fits, and the video fades to
black at the end. Every run also writes a -silent copy; when it already exists it is reused, so
switching the sound takes seconds (--force renders it again).

Everything is built in (animation, logo, fonts, sounds). With ffmpeg installed the sound is AAC
in an .mp4; with a built-in encoder it is 24-bit PCM in a .mov.

Usage: motion intro [OPTIONS] [SECONDS] [OUTPUT]

Arguments:
  [SECONDS]
          Length in seconds (at least 7)
          
          [default: 12.5]

  [OUTPUT]
          Output file [default: CodeOpsHQ-Intro-<length>s-<4K|1080p>-<sound>.mp4]

Options:
      --sound <NAME>
          Sound: original, bright, soft, cinematic, electronic, lofi, all or none
          
          [default: cinematic]

      --no-ending
          No fade at the end (to cut the intro yourself)

      --audio-only
          Write only the sound(s), as 24-bit WAV files

      --query <TEXT>
          Text typed into the search bar
          
          [default: "CodeOps HQ"]

      --tagline <TEXT>
          Tagline typed under the logo
          
          [default: "Programming, Linux and DevOps"]

      --logo <FILE.png>
          Another logo (PNG with transparency), fitted into the logo area

      --at <SECONDS>
          Write one PNG of the moment at SECONDS instead of a video

      --start <SECONDS>
          Start at SECONDS into the intro (to render a part of it; no minimum length then)
          
          [default: 0]

      --scale <N>
          Resolution multiplier: 1 = the canvas size (1920x1080), 2 = double (3840x2160)

      --4k
          3840x2160 (same as `--scale 2`)

      --1080
          1920x1080 (same as `--scale 1`)

  -j, --jobs <N>
          Worker threads for rendering (default: all CPU cores)

      --format <FORMAT>
          Output format [default: mp4, or mov with --transparent]

          Possible values:
          - mp4:  H.264 MP4 (no transparency)
          - mov:  ProRes 4444 MOV with alpha (for editors)
          - webm: VP9 WebM with alpha
          - png:  numbered PNG frames in a folder per scene

      --transparent
          Leave out the background and keep alpha, for overlays in your editor (mov, webm or png)

      --encoder <ENCODER>
          H.264 encoder for MP4: auto = ffmpeg if installed, else built-in x264, else built-in OpenH264

          Possible values:
          - auto:     ffmpeg if it is installed, otherwise the built-in x264, otherwise the built-in OpenH264
          - ffmpeg:   external ffmpeg (libx264, High profile)
          - x264:     the x264 encoder built into this program (High profile, GPL)
          - openh264: the OpenH264 encoder built into this program (Constrained Baseline, BSD-2-Clause)
          
          [default: auto]

      --fps <N>
          Frames per second [default: the scene file's fps; 30 for intro and frame]

      --crf <N>
          H.264 quality, lower = better: x264/ffmpeg CRF (OpenH264: quantizer CRF+2) [default: 17 at 4K, 18 below]

  -f, --force
          Overwrite outputs that already exist

  -h, --help
          Print help (see a summary with '-h')

SOUNDS (--sound):
  original     the sound of the old intro, re-timed to this animation
  bright       UI blips, sparkle, A-major pad
  soft         subtle, noise-based, low hit
  cinematic    trailer hits, reverse crash into a "braaam" (default)
  electronic   120 BPM, builds during the search, drops on the logo
  lofi         electric-piano chords, vinyl and typing, soft beat on the logo
  all          one video per sound (the picture is rendered once)
  none         the silent video only

VOICEOVER:
  Start the voiceover at about 4.5 s and make the intro VO length + 5.5 s (minimum 7 s).

EXAMPLES:
  motion intro 12.5                              -> CodeOpsHQ-Intro-12.5s-4K-cinematic.mp4
  motion intro 12.5 --sound lofi
  motion intro 12.5 --sound all                  one file per sound
  motion intro 14 my-intro.mp4 --sound original
  motion intro 15 --1080                         1920x1080 instead of 4K
  motion intro 15 --audio-only --sound all       only the sounds, as 24-bit WAVs
  motion intro 45 --no-ending                    no fade at the end (cut it yourself)
  motion intro 12.5 --transparent --sound none   alpha overlay (ProRes 4444 .mov)
  motion intro 12.5 --query "Your Channel" --tagline "Your tagline" --logo logo.png
  motion intro --at 5 still.png                  one PNG at t = 5 s

The typing sounds are timed to the default query (10 characters) and tagline (29 characters).
```

## motion frame

```text
Put a screen recording into the CodeOps HQ frame: the animated stage background, a rounded
frame with a soft shadow, and the recording scaled into it.

The recording can have any size, frame rate or length; variable-frame-rate recordings are
converted to a constant rate. It is read with ffmpeg when ffmpeg is installed (any format), and
otherwise with the built-in H.264 reader (MP4/MOV, as written by OBS, macOS and Windows).
The sound of the recording is not copied (add your voiceover in the editor).

Usage: motion frame [OPTIONS] [INPUT] [OUTPUT] [START] [DURATION]

Arguments:
  [INPUT]
          The screen recording

  [OUTPUT]
          Output file

  [START]
          Start time in the recording, in seconds
          
          [default: 0]

  [DURATION]
          Length in seconds [default: to the end of the recording]

Options:
      --decoder <DECODER>
          How to read the recording

          Possible values:
          - auto:    ffmpeg if installed, else the built-in reader
          - ffmpeg:  external ffmpeg (any format)
          - builtin: built-in: H.264 in MP4/MOV, decoded by OpenH264
          
          [default: auto]

      --label <TEXT>
          A small label at the top left (like the BG_recording_frame_labeled scene)

      --mask <FILE.png>
          Only write the recording-area mask (white rounded rectangle, grayscale PNG) to FILE

      --scale <N>
          Resolution multiplier: 1 = the canvas size (1920x1080), 2 = double (3840x2160)

      --4k
          3840x2160 (same as `--scale 2`)

      --1080
          1920x1080 (same as `--scale 1`)

      --format <FORMAT>
          Output format [default: mp4, or mov with --transparent]

          Possible values:
          - mp4:  H.264 MP4 (no transparency)
          - mov:  ProRes 4444 MOV with alpha (for editors)
          - webm: VP9 WebM with alpha
          - png:  numbered PNG frames in a folder per scene

      --transparent
          Leave out the background and keep alpha, for overlays in your editor (mov, webm or png)

      --encoder <ENCODER>
          H.264 encoder for MP4: auto = ffmpeg if installed, else built-in x264, else built-in OpenH264

          Possible values:
          - auto:     ffmpeg if it is installed, otherwise the built-in x264, otherwise the built-in OpenH264
          - ffmpeg:   external ffmpeg (libx264, High profile)
          - x264:     the x264 encoder built into this program (High profile, GPL)
          - openh264: the OpenH264 encoder built into this program (Constrained Baseline, BSD-2-Clause)
          
          [default: auto]

      --fps <N>
          Frames per second [default: the scene file's fps; 30 for intro and frame]

      --crf <N>
          H.264 quality, lower = better: x264/ffmpeg CRF (OpenH264: quantizer CRF+2) [default: 17 at 4K, 18 below]

  -j, --jobs <N>
          Worker threads for rendering (default: all CPU cores)

  -f, --force
          Overwrite outputs that already exist

  -h, --help
          Print help (see a summary with '-h')

DECODERS (--decoder):
  auto      ffmpeg if installed, else the built-in reader (default)
  ffmpeg    any format ffmpeg reads (HEVC, VP9, AV1, MKV, ...)
  builtin   H.264 in .mp4/.mov, decoded by the bundled OpenH264

RECORDING AREA:
  4K: 3120x1755 at (360, 260); 1080p: 1560x878 at (180, 130), corners rounded 24 px (CSS).

EXAMPLES:
  motion frame PR-1.mp4 PR-1-framed.mp4              whole clip, 4K
  motion frame PR-3.mp4 PR-3-framed.mp4 24.6 4.7     4.7 s starting at 24.6 s
  motion frame demo.mp4 demo-framed.mp4 0 10 --1080  1080p output
  motion frame demo.mkv demo-framed.mp4 --label "DEMO"
  motion frame --mask mask-4k.png                    the mask PNG (for frame-recording.sh)
  motion frame --mask mask-1080p.png --1080
```

## motion list

```text
List the scenes in a file with their lengths and the total

Usage: motion list [OPTIONS] <FILE>

Arguments:
  <FILE>
          Scene file (.yaml, .yml, .toml or .ron)

Options:
  -j, --jobs <N>
          Worker threads for rendering (default: all CPU cores)

  -h, --help
          Print help (see a summary with '-h')

EXAMPLE:
  motion list scenes/podman.yaml
```

## motion check

```text
Parse and validate a scene file without rendering anything.

Mistakes are reported with the file, line and column, and a suggestion where one fits:
  unknown field `colr`, expected one of ... (did you mean `color`?)

Text that is too long is a warning (the file still renders): it runs out of the picture, out of its
box or its width `w`, or it touches the border. So is typing in a `code` window that ends after the scene.
  scene "05_ports", element 3 (codebox "$ podman run -d --name web -p…"): the text runs 84 px out of
  its box on the right

Pictures (`image`) are read completely, and there is a warning when one is too small to look sharp in 4K,
runs out of the picture, or is an SVG with a font that is not installed. There is also one for
`captions` with words after the end of the scene, or, in a vertical video, in the place where phone apps
put their buttons.

Usage: motion check [OPTIONS] <FILE>

Arguments:
  <FILE>
          Scene file (.yaml, .yml, .toml or .ron)

Options:
  -j, --jobs <N>
          Worker threads for rendering (default: all CPU cores)

  -h, --help
          Print help (see a summary with '-h')

EXAMPLE:
  motion check scenes/podman.yaml
```

## motion elements

```text
Show the elements a scene can use, or the fields of one element

Usage: motion elements [OPTIONS] [NAME]

Arguments:
  [NAME]
          Element name, e.g. `node` or `codebox` (omit to list all)

Options:
  -j, --jobs <N>
          Worker threads for rendering (default: all CPU cores)

  -h, --help
          Print help (see a summary with '-h')

EXAMPLES:
  motion elements           every element with a one-line description
  motion elements node      all fields of `node`, with types and descriptions
  motion elements image     how to show a screenshot, a photo or a logo
  motion elements captions  the words of a voice, and the file they come from
```

## motion schema

```text
Print the JSON Schema for scene files (for editor autocomplete and checking)

Usage: motion schema [OPTIONS]

Options:
  -j, --jobs <N>
          Worker threads for rendering (default: all CPU cores)

  -h, --help
          Print help (see a summary with '-h')

EXAMPLE:
  motion schema > scene.schema.json
  then, first line of a YAML file:  # yaml-language-server: $schema=scene.schema.json
        first line of a TOML file:  #:schema scene.schema.json
```

## motion completions

```text
Print the shell completion script for bash, zsh, fish or PowerShell.

The install scripts set completions up for you. The script is small: on every Tab it asks motion
itself, so completions always match the installed version. Besides commands and options, Tab
completes scene files, scene names from the file on the command line (render, still, watch),
formats, encoders, sounds and element names.

Usage: motion completions [OPTIONS] <SHELL>

Arguments:
  <SHELL>
          The shell
          
          [possible values: bash, zsh, fish, powershell]

Options:
  -j, --jobs <N>
          Worker threads for rendering (default: all CPU cores)

  -h, --help
          Print help (see a summary with '-h')

SETUP (if you did not use the install script):
  bash        motion completions bash > ~/.local/share/bash-completion/completions/motion
              (or add to ~/.bashrc:  source <(motion completions bash))
  zsh         motion completions zsh > ~/.local/share/zsh/site-functions/_motion
              and in ~/.zshrc, before compinit:  fpath=(~/.local/share/zsh/site-functions $fpath)
              (or add to ~/.zshrc, after compinit:  source <(motion completions zsh))
  fish        motion completions fish > ~/.config/fish/completions/motion.fish
  PowerShell  motion completions powershell >> $PROFILE

EXAMPLES:
  motion completions zsh > ~/.local/share/zsh/site-functions/_motion
  source <(motion completions bash)
```

## motion elements (output)

```text
Elements (write them as `- name: { fields }` in a scene's `elements:` list):

  text      Text at (x, y) = top-left of its box
  label     Top-left section label in green mono caps, e.g. "03 · FIXING THE FRICTION"
  title     Headline
  node      Rounded diagram box with a mono title and an optional subtitle, centered
  card      Empty rounded panel with a shadow (put text on top with separate elements)
  chip      Pill badge
  codebox   One-line terminal / code box (JetBrains Mono 700)
  code      A code window with the lines of a real file, in color
  keys      Keyboard keys in a panel, with an optional text after them: `[Ctrl] [B]  my prefix`
  captions  The words of a voice, a few at a time, with the word that is being said in color
  icon      Check / cross / warning icon, `size` px square (top-left at x, y)
  image     A picture from a file: PNG, JPG, WebP or SVG
  number    Numbered circle
  arrow     Arrow that draws itself, then its head fades in
  line      Line (polyline) that draws itself, no head
  strike    Strike-through line (8 px) that grows from the left
  bar       Rounded bar that grows from the left
  box       Generic box: background, border, radius, shadows (dividers, frames, highlights)
  window    Card with a macOS-style title bar (traffic lights + a file name)
  spinner   Loading spinner (gray ring + green arc), `size` px square

Scene-level `chapter: { n, title, sub }` makes a chapter card.
Run `motion elements <name>` for the fields of one element.
```
