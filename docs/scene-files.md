# Scene files

A **scene file** describes one video. It holds a few optional settings and a list of **scenes**.
`motion` renders each scene to its own clip, named after the scene. Each scene is a length plus a
list of **elements**: titles, text, diagram boxes, arrows, code boxes, icons and more, each one
appearing at a given time with an entrance animation.

- [File formats](#file-formats)
- [Layout of a file](#layout-of-a-file)
- [Settings](#settings)
- [Scenes](#scenes)
- [Elements](#elements)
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
| `keys` | Keyboard keys in a panel with a text after them: `[Ctrl] [B]  my prefix`. |
| `window` | Code window with a macOS-style title bar. |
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

## Timing and animation

- Times are seconds from the start of the scene.
- `in: 2.4` makes an element appear 2.4 s into the clip, with its entrance animation. Without `in`,
  the element is visible from the first frame.
- `anim`: `up` (default: fade in while sliding up), `left`, `pop`, `fade`, `wipe` (typing reveal,
  good for code), `spin`.
- `dur`: animation length (default 0.6 s). `out`: fade the element out at that time.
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

It looks at the picture's edges, at the box of a `node`, `codebox`, `window`, `number` or `chip`, at the
`w` of a text, at a `box`, `card`, `window` or `node` that a text was put on, and at chapter titles that
need a second line.

## Editor support

`motion schema` prints a JSON Schema for scene files; the repository ships it as
[template/scene.schema.json](../template/scene.schema.json). With it, editors give you autocomplete,
field descriptions and error highlighting:

- **VS Code + YAML extension:** first line `# yaml-language-server: $schema=../scene.schema.json`
- **TOML (Taplo / Even Better TOML):** first line `#:schema ../scene.schema.json`

While editing, `motion watch video.yaml 05_ --at 6` re-renders a PNG preview every time you save.

## Writing scenes with Claude

[template/SCENE_GUIDE.md](../template/SCENE_GUIDE.md) is a self-contained prompt kit. Paste it into
Claude together with your narration and ask, for example:

> Write scenes like `15_ch3_volume-permissions` but for [topic]; time the reveals to this narration: …

Then `motion check` the result and `motion watch` it while you adjust positions and timing.
