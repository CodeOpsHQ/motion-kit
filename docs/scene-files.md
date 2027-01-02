# Scene files

A **scene file** describes one video. It holds a few optional settings and a list of **scenes**.
`motion` renders each scene to its own clip, named after the scene. Each scene is a length plus a
list of **elements**: titles, text, diagram boxes, arrows, code, pictures, captions, keyboard keys, icons and more, each one
appearing at a given time with an entrance animation.

- [File formats](#file-formats)
- [Layout of a file](#layout-of-a-file)
- [Settings](#settings)
- [Scenes](#scenes)
- [Elements](#elements)
- [Showing a file](#showing-a-file)
- [Showing a picture](#showing-a-picture)
- [Captions](#captions)
- [Keyboard shortcuts](#keyboard-shortcuts)
- [Timing and animation](#timing-and-animation)
- [Numbers, variables and math](#numbers-variables-and-math)
- [Colors](#colors)
- [Text markup](#text-markup)
- [Errors](#errors)
- [Editor support](#editor-support)
- [Writing scenes with Claude](#writing-scenes-with-claude)

The complete element reference, with every field and its default, is
**[template/SCENE_GUIDE.md](../template/SCENE_GUIDE.md)**. You can also run `motion elements` and
`motion elements <name>` in the terminal.

## File formats

The file extension picks the syntax. All three describe exactly the same structure, so you can use
whichever you like:

| Extension | Syntax | Example |
|---|---|---|
| `.yaml`, `.yml` | YAML | [examples/demo.yaml](../template/examples/demo.yaml) |
| `.toml` | TOML | [examples/demo.toml](../template/examples/demo.toml) |
| `.ron` | RON (Rusty Object Notation) | [examples/demo.ron](../template/examples/demo.ron) |

The three demo files render to byte-identical videos, and a test checks that they stay in sync.

## Layout of a file

```yaml
# yaml-language-server: $schema=../scene.schema.json   (editor autocomplete, optional)

size: 1920x1080              # optional settings ...
fps: 30
colors: { purple: "#A06BFF" }
background: { grid: true, glow: true }
vars: { x0: 330, w: 315 }

scenes:                      # ... and the scenes (required)
  - name: 04_ch1_title
    chapter: { n: 1, title: "Daemonless &amp; Rootless", sub: "Why Podman isn’t just a Docker clone" }

  - name: 05_ch1_who-runs-containers
    dur: 28
    vars: { y: 255 }
    elements:
      - label: "01 · DAEMONLESS &amp; ROOTLESS"
      - title: { text: "Who runs your containers?", size: 66 }
      - node: { x: "$x0", y: "$y", w: "$w", h: 170, title: docker, sub: "CLI · runs as you", color: b, in: 1.0 }
```

The same scene in TOML and RON:

```toml
[[scenes]]
name = "05_ch1_who-runs-containers"
dur = 28
elements = [
  { label = "01 · DAEMONLESS &amp; ROOTLESS" },
  { node = { x = 330, y = 255, w = 315, h = 170, title = "docker", sub = "CLI · runs as you", color = "b", in = 1.0 } },
]
```

```ron
(
  scenes: [
    (
      name: "05_ch1_who-runs-containers",
      dur: 28,
      elements: [
        label("01 · DAEMONLESS &amp; ROOTLESS"),
        node(x: 330, y: 255, w: 315, h: 170, title: "docker", sub: "CLI · runs as you", color: "b", in: 1.0),
      ],
    ),
  ],
)
```

## Settings

All settings are optional.

| Setting | Default | Meaning |
|---|---|---|
| `size` | `1920x1080` | Canvas size in CSS pixels, e.g. `1080x1920` for Shorts. `--scale 2` / `--4k` renders it at double resolution. |
| `fps` | `30` | Frames per second (1–240). |
| `colors` | brand palette | Override palette names (`g o w gr b line bg`) or add your own: `colors: { purple: "#A06BFF" }`. Overriding `g` recolors everything that is green by default, including the labels, checks, grid and glow. |
| `background` | grid + glow | `grid` and `glow`: `true`, `false`, or `{ color, opacity }`. `base`: `default` (navy gradient), `none` (transparent), one color, or a list of 3 gradient stop colors. |
| `fonts` | Inter + JetBrains Mono | `sans` and `mono`: one variable font file, or weight → file (`{ 700: fonts/Bold.ttf, 900: fonts/Black.ttf }`). Paths are relative to the scene file. |
| `code_theme` | `tokyonight-night` | Color theme of every `code` window, e.g. `dracula`; see [the list](#color-themes). |
| `vars` | none | Variables for every scene; see [Numbers, variables and math](#numbers-variables-and-math). |

The vertical Shorts example in [examples/shorts.yaml](../template/examples/shorts.yaml) uses most of
these settings.

## Scenes

| Field | Meaning |
|---|---|
| `name` | Output file name without extension, e.g. `05_ch1_who-runs-containers`. Must be unique. On the command line, scenes are selected by name prefix (`05_`). |
| `dur` | Length in seconds. Required unless the scene uses `chapter`. |
| `chapter` | `{ n, title, sub }` draws a chapter title card. The scene then defaults to 3.5 s, and any `elements` are drawn on top of the card. |
| `vars` | Variables for this scene only. They can use the file's variables. |
| `elements` | The elements, in paint order: later elements are drawn on top. |

## Elements

| Element | What it draws |
|---|---|
| `title` | Headline (Inter 900), top-left by default. |
| `text` | Any text, with markup; can be centered, have a stroke or a glow. |
| `label` | Section label top-left in green mono caps (`"03 · FIXING THE FRICTION"`). |
| `node` | The rounded diagram box: mono title + gray subtitle. |
| `card` | Empty rounded panel with a shadow; put text on top. |
| `chip` | Pill badge, outlined or filled. |
| `codebox` | One-line terminal or code box. |
| `code` | Code window with the lines of a real file, in color; lines can be typed and light up ([more](#showing-a-file)). |
| `image` | A picture from a file: PNG, JPG, WebP or SVG ([more](#showing-a-picture)). |
| `captions` | The words of a voice, a few at a time, with the spoken one in color ([more](#captions)). |
| `keys` | Keyboard keys in a panel with a text after them: `[Ctrl] [B]  my prefix` ([more](#keyboard-shortcuts)). |
| `window` | Empty window with a macOS-style title bar; for code use `code`. |
| `icon` | ✓ / ✗ / ⚠ (`kind: check`, `cross` or `warn`). |
| `number` | Numbered circle, for lists and recaps. |
| `arrow` | Arrow that draws itself: `from` + `to`, or `points` for an elbow. |
| `line` | Line that draws itself, without a head. |
| `strike` | Strike-through that grows from the left. |
| `bar` | Rounded bar that grows from the left (timelines, underlines). |
| `box` | Generic box: background, border, radius, dashed, shadows (dividers, frames, highlights). |
| `spinner` | Loading spinner. |

Run `motion elements node` (or any other name) to see every field of an element with its type and
default.

## Showing a file

`code` puts a real file in a window, so what the video shows is what you tested:

```yaml
- code:
    x: 360
    y: 130
    w: 1200
    file: files/web.container             # the path starts at the folder of the scene file
    in: 0.2
    type: [{ lines: "6-7", at: 1.5 }]     # these two lines are typed, the lines below move down
    mark: [{ find: PublishPort, at: 5 }]  # then this line lights up and the others get darker
```

![The code window after the typing, with one line marked](images/code.webp)

- **The lines** have the numbers of the file, also when `lines: "5-20"` shows only a part of it. A line
  can be a number (`7`), a range (`"7-9"`), several (`"3, 7-9"`, only for `mark`) or the line with some
  text in it (`find`), which stays right when the file changes.
- **Typing** (`type`) goes letter by letter with a cursor, 25 letters per second; `dur: 2` makes it take
  exactly 2 seconds. Without `lines` it types everything. For a long file use `by: line`: the lines
  appear quickly one after another.
- **Marks** end at `until`, or when the next mark starts. `color: o` for a warning.
- **The letters** get as big as the window allows (18 to 40 px), and the window as high as the lines
  need. Set `size` and `h` to decide it yourself. Signs like `--` and `://` are never joined.
- **The language** comes from the file name: more than 200 are known, also systemd units, Quadlets and
  the configs of tmux, Sway, Ghostty and kitty. Set `lang` when the name doesn't tell it, as a name or a
  file ending: `lang: rust`, `lang: sh`, `lang: conf`.
- **The code itself** can also be in the scene file: `text: |` instead of `file`. Then set `lang` and,
  if you like, `title`.

| You want | Write |
|---|---|
| the file, without typing | `file: web.container` |
| a part of it | `lines: "5-20"` |
| everything typed | `type: [{ at: 0.6 }]` |
| everything typed in 4 seconds | `type: [{ at: 0.6, dur: 4 }]` |
| a long file, line after line | `type: [{ at: 0.6, by: line }]` |
| two places typed one after the other | `type: [{ lines: 3, at: 1 }, { lines: "7-8", at: 4 }]` |
| a line lights up for 2 seconds | `mark: [{ find: "Image=", at: 3, until: 5 }]` |

`motion watch` renders again when the shown file changes, and `motion check` warns when a line is too
long or the typing ends after the scene. Example: [template/examples/code.yaml](../template/examples/code.yaml).

### Color themes

The default is `tokyonight-night`, with the colors Neovim shows. `code_theme: dracula` at the top of the
scene file changes every window, `theme: dracula` only one.

| | |
|---|---|
| Dark | `tokyonight-night` `catppuccin-mocha` `catppuccin-macchiato` `catppuccin-frappe` `dracula` `gruvbox-dark` `nord` `one-dark` `monokai` `solarized-dark` |
| Light | `catppuccin-latte` `gruvbox-light` `one-light` `solarized-light` `github-light` |

## Showing a picture

`image` puts a screenshot, a photo, a logo or a QR code into a scene:

```yaml
- image:
    file: ../../docs/images/code.webp     # the path starts at the folder of the scene file
    x: 480
    y: 260
    w: 960                                # the height comes from the shape of the picture
    radius: 20
    border: { width: 3, color: g }
    shadows: [{ y: 24, blur: 70, color: "rgba(0,0,0,0.55)" }]
    in: 0.3
    anim: pop
```

![A logo and a round photo](images/image.webp)

- **The size** is `w` or `h`, in px of the scene. A picture is never stretched. With both, all of it is
  shown in the middle of the box; `fit: cover` fills the box instead and cuts off the rest.
- **The files** are PNG, JPG, WebP and SVG. Photos are turned the way the phone was held, and photos
  with a color profile (Display P3) keep their colors.
- **Sharpness.** In 4K a picture is drawn with two pixels for each px of the scene: one that is 1920
  pixels wide looks perfect up to `w: 960`, and good up to about `w: 1440`. `motion check` warns about
  larger ones. An SVG is sharp at every size.
- **A part of a picture** is `crop: [x, y, w, h]`, in the picture's own pixels. `pixels: true` enlarges
  with hard edges, to show the pixels of a screenshot.
- **The border** is drawn on the edge of the picture, and `radius` rounds its corners: half of the size
  makes a circle. Transparent pictures (logos) stay transparent.
- **Text in an SVG** needs its font installed, otherwise Inter is used and `motion check` warns. To be
  safe, save the logo with its text as paths, or as a large PNG.

| You want | Write |
|---|---|
| a logo, 300 px high | `h: 300` |
| a photo that fills the whole scene | `x: 0, y: 0, w: 1920, h: 1080, fit: cover` |
| a round photo | `w: 400, h: 400, fit: cover, radius: 200` |
| a small part, very large | `w: 1400, crop: [100, 200, 140, 30], pixels: true` |
| a QR code | `w: 420`, with white space around the code in the picture itself |

`motion watch` renders again when the picture changes. Example:
[template/examples/image.yaml](../template/examples/image.yaml).

## Captions

`captions` shows the words of a voice, a few at a time, with the word that is being said in color:

```yaml
- captions: { file: files/words.json, y: 1300 }
```

![Three moments of a vertical video with captions](images/captions.webp)

The file is a list of the words with their times in seconds (JSON):

```json
[
  { "word": "Podman", "start": 0.40, "end": 0.84 },
  { "word": "runs", "start": 0.84, "end": 1.06 }
]
```

- **The times** begin at the start of the scene. `end` can be left out: then a word lasts until the next
  one, but not longer than 0.9 s.
- **The groups** make themselves: three words, or fewer when they are long. A comma or the end of a
  sentence starts a new group, and the last word of a sentence doesn't stand alone when there is space.
  Without a next group, a group stays 0.7 s longer.
- **The size** is 40 px by default, which is smaller than a title. A group that is wider than `w` gets a
  second line under the first.
- **A command** that is one entry (`"podman ps,"`) lights up as a whole and is never split.
- **The dark edge** around the letters keeps them readable on every video. It has the color `bg`, the
  other words have the color `w`.

| You want | Write |
|---|---|
| larger letters | `size: 50` |
| another color | `color: o` |
| one word at a time | `words: 1, size: 70` |
| longer groups for a wide video | `words: 6, y: 930, size: 50` |

For a layer over your own video, render without the background: `motion render captions.yaml out
--transparent`. A scene has no sound, so the voice stays in your video. `motion still` and `motion watch`
show the end of the scene, when the last word may be gone: choose a moment with `--at 3`.

**Getting the words.** Any tool that writes times for words will do; more fields than these three are
fine. With [Whisper](https://github.com/openai/whisper):

```bash
whisper voice.wav --word_timestamps True --output_format json
jq '[.segments[].words[]]' voice.json > words.json
```

Read the words once before you publish: Whisper guesses the spelling of names and commands.

Example: [template/examples/captions.yaml](../template/examples/captions.yaml).

## Keyboard shortcuts

`keys` draws keyboard keys in a panel with a text after them, one key after the other:

```yaml
- keys: { y: 818, keys: ["Ctrl", "B"], text: "my prefix", in: 0.05 }
```

![Two keys with a text](images/keys.webp)

- Each entry of `keys` is one key cap. `"Ctrl+Space"` in one entry stays one key.
- All widths come from the text, and the panel is centered. `x` moves its left edge, `y: 818` is the
  bottom of the picture, and `size` (44) is the size of the letters.
- `text` is optional and accepts [markup](#text-markup). `color: o` is for a shortcut that doesn't work.
- To lay it over a screen recording, render it without the background:
  `motion render keys.yaml out --transparent`. The panel itself is solid, so it stays readable over any
  picture.

Example: [template/examples/keys.yaml](../template/examples/keys.yaml).

## Timing and animation

- Times are seconds from the start of the scene.
- `in: 2.4` makes an element appear 2.4 s into the clip, with its entrance animation. Without `in`,
  the element is visible from the first frame (and has no entrance animation).
- `anim`: `up` (default: fade in while sliding up), `left`, `pop`, `fade`, `wipe` (typing reveal,
  good for code), `spin`.
- `dur`: animation length (default 0.6 s). `out`: fade the element out at that time
  (0.35 s), with or without `in`.
- Arrows and lines draw themselves from `in` over `dur`.
- Match `in` to the narration, leave 0.3–1.5 s between reveals, and end the scene 1–2 s after the
  last one.

## Numbers, variables and math

Any number can also be a string expression:

```yaml
vars: { x0: 330, w: 315, gap: 90 }
...
      - node:  { x: "$x0 + $w + $gap", y: 255, w: "$w", h: 170, title: podman }
      - arrow: { from: ["$x0 + $w + 8", 340], to: ["$x0 + $w + $gap - 8", 340] }
      - text:  { x: 0, y: 700, w: "$W", center: true, text: "centered on any canvas" }
```

- Operators `+ - * / %`, parentheses and unary minus.
- Functions `min max round floor ceil abs`.
- Variables are written with `$`. `$W` and `$H` are the canvas width and height.
- Scene variables can use file variables, and variables can use each other in any order. A loop
  (`a` uses `b`, `b` uses `a`) is reported as an error.

## Colors

- Palette names: `g` green, `o` orange, `b` blue, `w` white, `gr` gray, `line` border color, `bg`
  dark background. The long names `green orange blue white gray` work too.
- Your own names from `colors:`.
- `"#RRGGBB"`, `"#RGB"`, `"#RRGGBBAA"`, `"rgb(61,220,132)"`, `"rgba(61,220,132,0.45)"`, `transparent`.

Brand meaning: green = good / recommended, orange = warning / avoid, blue = neutral, gray =
secondary. See [BRAND.md](../BRAND.md).

## Text markup

Every text field accepts a small HTML-like markup:

| Markup | Effect |
|---|---|
| `<span class="g">…</span>` | color by palette name (also `o b w gr`, custom names) |
| `<span class="mono">…</span>` | JetBrains Mono; combine classes: `class="mono g"` |
| `<span style="font-family:Inter;font-weight:800;font-size:36px;color:#FF8A3D">…</span>` | inline style |
| `<br>` | line break |
| a space | several in a row (or a new line) count as one, like in HTML; write `&nbsp;` for more |
| `&amp; &lt; &gt; &nbsp; &quot;` | entities (write `&amp;` for `&`) |
| `<span class="g" data-in="0.2" data-anim="blink">▌</span>` | blinking cursor |
| `<span data-in="0" data-anim="dots"></span>` | animated "…" |

Typographic characters such as `’ “ ” → ← · — …` can be typed directly.

## Errors

Scene files are checked strictly, so a typo never slips through silently. Run `motion check` to
validate a file without rendering:

```text
$ motion check video.yaml
error: video.yaml: scenes[0].elements[3].node: unknown field `colr`, expected one of `x`, `y`, `w`,
`h`, `title`, `sub`, `color`, … at line 11 column 88 (did you mean `color`?)

$ motion check video.yaml
error: video.yaml: scene "hello", element 3 (node): field y: unknown variable $yy (did you mean $y?)
```

Unknown fields, elements, colors and variables, bad sizes, missing `dur`, duplicate scene names and
variable loops are all reported with their location and, where possible, a suggestion.

`motion check` also measures the text. One that is too long is never cut: it runs out of the picture
or over the border of its box. That is a warning, the file still renders:

```text
$ motion check video.yaml
warning: scene "05_ports", element 3 (codebox "$ podman run -d --name web -p…"): the text runs 84 px out of its box on the right
warning: scene "07_keys", element 2 (text "every window"): the text touches the border of the box behind it on the right
video.yaml: ok, 12 scenes, 1920x1080 @ 30 fps, 2 warnings
```

It measures for 1080p and for 4K, and looks at the picture's edges, at the box of a `node`, `codebox`, `window`, `number` or `chip`, at the
`w` of a text, at a `box`, `card`, `window` or `node` that a text was put on, and at chapter titles that
need a second line. In a `code` window it names the line of the file, and it warns when the typing or a
mark ends after the scene.

Every [picture](#showing-a-picture) is read completely, so a broken file is an error here and not in the
middle of a long render. There is a warning for a picture that is shown much larger than it is, one that
runs out of the scene because its height follows from `w`, and an SVG whose font isn't installed.

[Captions](#captions) get a warning when words come after the end of the scene, when a word is wider than
`w`, and, in a vertical video, when they are in the places where Shorts, TikTok and Reels put their buttons
and texts (in 1080x1920: below y 1590 and to the right of x 950).

## Editor support

`motion schema` prints a JSON Schema for scene files; the repository ships it as
[template/scene.schema.json](../template/scene.schema.json). With it, editors give you autocomplete,
field descriptions and error highlighting:

- **VS Code + YAML extension:** first line `# yaml-language-server: $schema=../scene.schema.json`
- **TOML (Taplo / Even Better TOML):** first line `#:schema ../scene.schema.json`

While editing, `motion watch video.yaml 05_ --at 6` re-renders a PNG preview every time you save, also
when you save a file that `code`, `image` or `captions` shows.

## Writing scenes with Claude

[template/SCENE_GUIDE.md](../template/SCENE_GUIDE.md) is a self-contained prompt kit. Paste it into
Claude together with your narration and ask, for example:

> Write scenes like `15_ch3_volume-permissions` but for [topic]; time the reveals to this narration: …

Then `motion check` the result and `motion watch` it while you adjust positions and timing.
