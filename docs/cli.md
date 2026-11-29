# Command-line reference

`motion` is one program with several commands. This page is the output of `motion --help` and
`motion help <command>` (regenerate it with `docs/gen-cli.sh`).

- [motion](#motion)
- [motion render](#motion-render)
- [motion still](#motion-still)
- [motion watch](#motion-watch)
- [motion list](#motion-list)
- [motion check](#motion-check)
- [motion elements](#motion-elements)
- [motion schema](#motion-schema)

## motion

```text
Render CodeOps HQ motion graphics from scene files (YAML, TOML or RON).

A scene file describes one video: a list of scenes, each with a length and a list of elements
(titles, text, diagram boxes, arrows, code boxes, icons, ...) that appear at given times. motion
renders every scene to its own clip: MP4, transparent MOV/WebM overlays, PNG frames or stills.
Fonts and H.264 encoders are built in; no browser, Node or recompiling is needed.

Usage: motion [OPTIONS] <COMMAND>

Commands:
  render    Render scenes to video (MP4, MOV, WebM) or PNG frame sequences
  still     Render one PNG per scene (its end state, or the moment given by --at)
  watch     Re-render PNG previews every time the scene file is saved (Ctrl+C to stop)
  list      List the scenes in a file with their lengths and the total
  check     Validate a scene file without rendering
  elements  Show the elements a scene can use, or the fields of one element
  schema    Print the JSON Schema for scene files (for editor autocomplete and checking)
  help      Print this message or the help of the given subcommand(s)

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
  motion elements node                        fields of one element

SCENE FILES:
  The extension picks the syntax: .yaml/.yml, .toml or .ron (same structure in all three).
  Scenes are selected by name prefix: `05_` matches `05_ch1_who-runs-containers`.
  Any number can be an expression with variables: x: "$x0 + $w / 2".

ENCODERS (MP4):
  auto (default) uses ffmpeg if it is installed, otherwise the built-in x264, otherwise the
  built-in OpenH264. MOV and WebM always need ffmpeg. See `motion render --help`.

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
          Resolution multiplier: 2 renders a 1920x1080 file at 3840x2160
          
          [default: 1]

      --4k
          Same as `--scale 2` (3840x2160 for a 1920x1080 file)

      --format <FORMAT>
          Output format [default: mp4, or mov with --transparent]

          Possible values:
          - mp4:  H.264 MP4 (no transparency)
          - mov:  ProRes 4444 MOV with alpha (for editors)
          - webm: VP9 WebM with alpha
          - png:  numbered PNG frames in a folder per scene

      --transparent
          Leave out the background (base, grid, glow) and keep alpha, for overlays in your editor

      --encoder <ENCODER>
          H.264 encoder for MP4 output

          Possible values:
          - auto:     ffmpeg if it is installed, otherwise the built-in x264, otherwise the built-in OpenH264
          - ffmpeg:   external ffmpeg (libx264, High profile)
          - x264:     the x264 encoder built into this program (High profile, GPL)
          - openh264: the OpenH264 encoder built into this program (Constrained Baseline, BSD-2-Clause)
          
          [default: auto]

  -f, --force
          Re-render scenes even if the output file already exists

  -j, --jobs <N>
          Worker threads for rendering (default: all CPU cores)

  -h, --help
          Print help (see a summary with '-h')

FORMATS:
  mp4    H.264, yuv420p, BT.601 limited range (default)
  mov    ProRes 4444 with alpha (default with --transparent; needs ffmpeg)
  webm   VP9 with alpha (needs ffmpeg)
  png    numbered PNG frames in out/<scene>/ (with alpha when --transparent)

ENCODERS (--encoder, MP4 only):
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
          Resolution multiplier: 2 renders a 1920x1080 file at 3840x2160
          
          [default: 1]

      --4k
          Same as `--scale 2` (3840x2160 for a 1920x1080 file)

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
Watch a scene file and re-render PNG previews of the selected scenes every time it is saved.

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
          Resolution multiplier: 2 renders a 1920x1080 file at 3840x2160
          
          [default: 1]

      --4k
          Same as `--scale 2` (3840x2160 for a 1920x1080 file)

  -j, --jobs <N>
          Worker threads for rendering (default: all CPU cores)

  -h, --help
          Print help (see a summary with '-h')

EXAMPLES:
  motion watch scenes/podman.yaml 15_ --at 6             preview/15_....png at t = 6 s
  motion watch video.yaml 05_,06_ -o /tmp/preview        several scenes, other folder
  motion watch video.yaml 05_ --scale 2                  4K preview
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
  icon      Check / cross / warning icon, `size` px square (top-left at x, y)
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
