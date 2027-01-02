# CodeOps HQ scene files: guide (paste this into Claude to write new scenes)

You are writing a **scene file** for `motion`, a renderer that turns it into the motion graphics of a
CodeOps HQ YouTube video (chapter cards, diagrams, terminal boxes, typed code, recap, end
screen). One file = one
video; each scene becomes one clip. Write the file in **YAML** unless asked for TOML or RON.
Output only the file, then a one-line list of the scenes and their lengths.

Render it with `motion render video.yaml out` (MP4) or check it with `motion check video.yaml`.

## Canvas, time, look
- Canvas **1920×1080** CSS px (unless `size:` says otherwise), origin top-left, x right, y down.
  Keep content inside x 80–1840, y 50–1030. Built-ins `$W` / `$H` are the canvas size.
- Times are seconds from the start of the scene. 30 fps. Elements appear at `in:` with an entrance
  animation (0.6 s); without `in:` they are visible from the first frame.
- Dark navy animated background (grid + green glow) is drawn automatically behind every scene.
- Brand look (follow it):
  - `label` top-left on content scenes: section number + name in caps, e.g. `"03 · FIXING THE FRICTION"`.
  - `title` at y 100, size 66–96 (default 76).
  - Body text 40–60 px; captions 26–38 px gray (`gr`).
  - Colors carry meaning: green `g` = good / recommended / Podman; orange `o` = warning / avoid / root;
    blue `b` = neutral steps and tools; gray `gr` = secondary text; white `w` = normal text.
  - Reveal things in the order the narration mentions them. Leave 0.3–1.5 s between reveals.
  - End each scene 1–2 s after the last reveal (`dur`).

## File layout
```yaml
# optional settings
size: 1920x1080            # e.g. 1080x1920 for Shorts
fps: 30
colors: { purple: "#A06BFF" }   # add names, or override g o w gr b line bg
background: { grid: true, glow: true, base: default }   # base: default | none | "#hex" | [3 colors]
vars: { x0: 330, w: 315 }       # usable in any number as "$x0"
# code_theme: dracula           # other colors for every `code` window; leave it out for the brand look

scenes:
  - name: 05_ch1_who-runs-containers   # output file name: NN_section_slug
    dur: 28                            # seconds
    vars: { y: 255 }                   # scene-local variables
    elements:                          # painted in order (later = on top)
      - label: "01 · DAEMONLESS &amp; ROOTLESS"
      - title: { text: "Who runs your containers?", y: 100, size: 66 }
      - node: { x: "$x0", y: "$y", w: "$w", h: 170, title: "docker", sub: "CLI · runs as you", color: b, in: 1.0 }
  - name: 04_ch1_title
    chapter: { n: 1, title: "Daemonless &amp; Rootless", sub: "Why Podman isn’t just a Docker clone" }
```

## Numbers, variables, colors
- Any number may be an expression string: `"$x0 + $w + 8"`, `"$y + $h / 2"`, `"($W - 600) / 2"`,
  `"max($a, 3)"`. Operators `+ - * / %`, parentheses, `min max round floor ceil abs`. Variables need `$`.
- Colors: `g o w gr b line bg` (or `green orange white gray blue`), custom names from `colors:`,
  `"#RRGGBB"`, `"#RRGGBBAA"`, `"rgba(61,220,132,0.45)"`, `transparent`.
- Quote strings that contain `: # { } [ ] , & * ? | > ' "` or start with a digit/`-`. Use single quotes
  around text that contains double quotes (markup).

## Text markup (in any text field)
`<span class="g">green</span>` (also `o b w gr mono`, custom color names, and combinations like
`class="mono g"`), `<span style="font-family:Inter;font-weight:800;font-size:36px;color:#FF8A3D">…</span>`,
`<br>` line break, entities `&amp; &gt; &lt; &nbsp; &quot;`. Special spans:
`<span class="g" data-in="0.2" data-anim="blink">▌</span>` (blinking cursor) and
`<span data-in="0" data-anim="dots"></span>` (animated "..." ).
Write `&amp;` for `&`. Typographic quotes `’ “ ”` and `→ ← · — …` are fine.

## Animation fields (most elements)
`in` (appear time), `anim`: `up` (default) | `left` | `pop` | `fade` | `wipe` (typing reveal, good for
code) | `spin`, `dur` (default 0.6), `out` (fade-out time, works without `in` too).

## Elements
Defaults in brackets. All sizes in px.

| element | fields | notes |
|---|---|---|
| `text` | `x y text`, `size`[48] `weight`[700: 600/700/800/900] `mono` `color`[w] `w` `center` `ls` `lh`[1.15] `nowrap` `stroke:{width,color}` `glow:{blur,color}` + anim | x,y = top-left of the text box. For centered lines use `x: 0, w: 1920, center: true`. |
| `label` | `"TEXT"` | green mono caps at (80, 52). |
| `title` | `text`, `x`[80] `y`[100] `size`[76] `w` `center` `color` `in`[0.15] | weight 900, slides up. |
| `node` | `x y w h title`, `sub` `color`[line] `tsize`[40] `tcolor` `ssize`[26] `dashed` `glow` + anim | rounded diagram box, mono title + gray subtitle, centered. Typical 300–420 × 140–200. |
| `card` | `x y w h`, `color`[line] `bg` + anim | empty panel; put text on top with `text`. Warning card: `color: o, bg: "rgba(40,20,8,0.85)"`. |
| `chip` | `x y h text`, `color`[g] `fill` `w` `size`[30] + anim | pill badge; `fill: true` = solid with dark text. |
| `codebox` | `x y w h text`, `size`[48] `center` `color`[line border] + anim | terminal line, mono. Typical h 100–160. Text: `'<span class="g">$</span> podman ps'` (several spaces count as one; `&nbsp;` for more). |
| `code` | `x y w`, `file` (path from the scene file) or `text`, `title`[file name] `lines`["5-20"] `lang` `theme`[tokyonight-night] `size`[as big as fits] `h` + anim; `type: [{ lines: "7-8", at, dur, by: letter \| line }]`; `mark: [{ lines: 7, at, until, color }]` | a real file in a code window, colored by itself. `type` types lines into the file (without `lines`: all of it; `by: line` for more than ~5 lines), `mark` lights lines up. `find: "text"` can replace `lines`. Line numbers are those of the file. Another theme for every window: `code_theme: dracula` at the top of the file. |
| `image` | `x y file` (PNG, JPG, WebP, SVG; path from the scene file), `w` or `h` or both, `fit`[contain \| cover] `crop: [x, y, w, h]` (pixels of the picture) `pixels` `radius` `border:{width,color}` `shadows:[…]` + anim | a real picture: screenshot, photo, logo, QR code. Never stretched: with only `w` the height follows. `fit: cover` fills `w` × `h`. Round: `w` = `h`, `cover`, `radius` = half. `pixels: true` enlarges with hard edges. |
| `captions` | `y`, `file` (JSON from the scene file's folder: `[{"word": "Hello", "start": 0.4, "end": 0.8}, …]`), `size`[40] `color`[g] `words`[3] `w`[76% of the width] | the words of a voice, a few at a time, centered, the spoken one in `color`. Groups, times and line breaks are automatic; no `in`/`out`. In 1080x1920: `y: 1300`. |
| `keys` | `y keys: ["Ctrl", "B"]`, `x`[centered] `text` `color`[g] `size`[44] `in` `out` | keyboard keys in a panel (128 px high), for shortcuts over a recording: y 818 = bottom. The width comes from the text. One key per entry; `"Ctrl+Space"` is one key too. |
| `icon` | `kind: check \| cross \| warn`, `x y`, `size`[48] + anim | check = green, cross/warn = orange. Usually `anim: pop`, size 64–72. |
| `number` | `x y n`, `size`[84] `color`[g] + anim | numbered circle (lists, recap). |
| `arrow` | `from: [x,y]` + `to: [x,y]` or `points: [[x,y], …]`, `color`[gr] `width`[5] `in` `dur` | draws itself, head at the end. Leave ~8 px gap to the boxes it connects. |
| `line` | `points`, `color` `width` `in` `dur` | like arrow, no head. |
| `strike` | `x y w color`, `in` `dur`[0.5] | 8 px line growing from the left (cross something out). |
| `bar` | `x y w h color`, `in` `dur`[0.8] | rounded bar growing from the left (timelines, underlines). |
| `box` | `x y w h`, `bg` `border:{width,color}` `radius` `dashed` `shadows:[{x,y,blur,spread,color}]` + anim | generic box: dividers (`h: 2, bg: line`), highlights, frames. |
| `window` | `x y w h title` + anim | card with macOS title bar (file name). For code use `code`; put other text on top with `text` (mono 42, wipe). |
| `spinner` | `x y`, `size`[120], `in` `out` | loading spinner (spins by default). |

Scene-level `chapter: { n, title, sub }` makes a chapter card (3.5 s unless `dur` is set).

## Three complete scenes to copy
```yaml
scenes:
  - name: 12_ch2_full-image-names
    dur: 10
    elements:
      - label: "02 · INSTALL"
      - title: { text: "Use full image names", y: 100, size: 88 }
      - icon: { kind: cross, x: 160, y: 345, size: 72, in: 1.0, anim: pop }
      - codebox: { x: 270, y: 320, w: 1490, h: 130, text: '<span class="o">nginx</span>&nbsp;&nbsp;<span class="gr" style="font-family:Inter;font-weight:600;font-size:40px">→ may ask which registry you mean</span>', size: 60, in: 1.0, anim: left }
      - icon: { kind: check, x: 160, y: 545, size: 72, in: 2.2, anim: pop }
      - codebox: { x: 270, y: 520, w: 1490, h: 130, text: '<span class="g">docker.io/library/nginx</span>', size: 60, in: 2.2, anim: left, color: g }
      - text: { x: 0, y: 760, text: "Podman doesn’t assume Docker Hub.", size: 50, weight: 700, w: 1920, center: true, in: 3.6 }

  - name: 24_ch5_file-to-service
    dur: 14
    vars: { x0: 100, x1: 750, x2: 1400, w: 420, y: 360, h: 190 }
    elements:
      - label: "05 · QUADLETS"
      - title: { text: "From file to running service", y: 100, size: 76 }
      - node: { x: "$x0", y: "$y", w: "$w", h: "$h", title: "web.container", sub: "the file you write", color: w, in: 0.8, tsize: 42 }
      - node: { x: "$x1", y: "$y", w: "$w", h: "$h", title: "web.service", sub: "generated by Quadlet", color: b, in: 2.4, tsize: 42 }
      - node: { x: "$x2", y: "$y", w: "$w", h: "$h", title: "container", sub: "running · rootless", color: g, in: 4.0, tsize: 42, glow: true }
      - text: { x: "$x0 + $w", y: "$y + 30", text: "daemon-reload", size: 26, weight: 700, mono: true, color: b, w: 230, center: true, in: 1.8, anim: fade }
      - arrow: { from: ["$x0 + $w + 15", "$y + $h / 2"], to: ["$x1 - 15", "$y + $h / 2"], in: 1.6, color: b }
      - arrow: { from: ["$x1 + $w + 15", "$y + $h / 2"], to: ["$x2 - 15", "$y + $h / 2"], in: 3.2, color: g }
      - codebox: { x: 300, y: 680, w: 1320, h: 100, text: '<span class="g">$</span>&nbsp;<span class="w">systemctl --user daemon-reload</span>', size: 40, in: 5.0, anim: wipe, dur: 0.8 }

  - name: 25_ch5_publish-a-port        # a real file: two lines are typed, then explained one by one
    dur: 11
    elements:
      - label: "05 · QUADLETS"
      - code: { x: 360, y: 130, w: 1200, file: files/web.container, in: 0.2, type: [{ lines: "6-7", at: 1.5 }], mark: [{ find: PublishPort, at: 5.2 }, { find: "Volume=", at: 7.6 }] }
```
More examples: `scenes/podman.yaml` (a whole video, 30 scenes) and `examples/`.

## Checklist before answering
- Every scene has a unique `name` and a `dur` (or `chapter`).
- Only the fields listed above (misspelled fields are errors). `in` values are within `dur`.
- Text fits: roughly 0.55 × size px per character for Inter, 0.6 × size for mono; widen boxes or
  shrink text if needed. Nothing goes past x 1840. `motion check` measures it and warns.
- Config files, scripts and code are a `code` element with `file:`, never text lines put on a `window`.
  Typing takes about 1 s per 25 letters: let it end before the next `mark` and before `dur`.
- Real logos, screenshots and photos are an `image` with `file:`, never drawn with boxes. Only use files
  you were given; ask for the size of a screenshot (sharp in 4K: up to half its pixel width as `w`).
- Spoken words on the screen are one `captions` element with the word file you were given, never many `text`
  elements. In a vertical video keep everything important above y 1590 and left of x 950 (app buttons).
- Arrows start/end ~8 px outside the boxes they connect; vertical centers line up (`y + h / 2`).
