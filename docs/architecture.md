# How motion works

`motion` is a single Rust program, about 10,000 lines in [`template/src/`](../template/src). It
replaced a Node + headless Chrome pipeline that rendered HTML pages frame by frame, and it is
carefully matched to those old renders, so new clips look identical to the existing videos.

```
scene file (YAML / TOML / RON)
   │  scenefile/mod.rs     parse by extension → one serde model (scenefile/model.rs)
   │  scenefile/expr.rs    evaluate "$x0 + $w / 2" expressions, $W/$H, cycle detection
   ▼
scenefile/build.rs         theme, canvas, fonts, background options; each element → helpers
   │  scenefile/fit.rs     text that is too long, pictures that are too small → the warnings of `motion check`
   ▼
helpers.rs                 the building blocks: txt, node, card, chip, codebox, keys, arrow, …
   │  code.rs              the `code` element: lines on a letter grid, typing, room for new lines, marks
   │  syntax.rs            its colors: the languages and themes of bat (syntect, two-face) and assets/syntax/
   │  captions.rs          the `captions` element: words → groups, one element for each spoken word
   │  picture.rs           the files of `image`: PNG, JPG, WebP (image), SVG (resvg), color profiles, scaling
   ▼
scene.rs                   sprites (pre-rendered layers) + animation tracks per element
   │  text.rs              markup parser, line layout with CSS-like metrics
   │  fonts.rs             embedded fonts, rustybuzz shaping, glyph outlines, fallbacks
   │  paint.rs             tiny-skia paths, rounded rects, blur, colors
   ▼
per frame (rayon, all cores):  background.rs draws the stage → sprites composited at time t
   ▼
output.rs                  frame → YUV/RGBA → sink:
                             ffmpeg pipe · x264.rs (+ x264_shim.c) · openh264.rs · PNG
   ▼
mp4mux.rs                  MP4 / QuickTime writer for the built-in encoders (faststart, avcC,
                           ctts, colr; 24-bit lpcm sound track in .mov)

intro.rs                   motion intro: the channel intro animation drawn per frame, the sounds
                           (audio.rs: FLAC pieces embedded from assets/, mixed like make-intro.sh)
frame.rs                   motion frame: stage + frame box (helpers/scene) + the recording, read by
                           ffmpeg or by mp4read.rs + OpenH264's decoder, scaled with Lanczos-3
cli.rs                     options every rendering command shares (size, format, encoder, crf, fps)
```

## Rendering

- **Sprites.** Each element is rendered once into a pre-multiplied RGBA sprite at the output scale
  (text, boxes, shadows and glows). A frame is then just the background plus sprites composited with
  per-element opacity and transforms: slide, scale, wipe clip. That keeps frame rendering cheap.
- **Parallelism.** Frames are rendered in batches across all cores with rayon. A writer thread
  feeds the encoder in order, and buffers are recycled between batches.
- **Background.** A navy radial gradient, a drifting 60 px grid masked toward the edges, and a soft
  green glow, all computed per frame. The drift speeds tie to the grid size, so 16 s loops are
  seamless.

- **Tracks.** The lines of a `code` window are sprites too. A track per line says when each letter
  becomes visible (a clip at its right edge), when the line moves down to make room for new ones, and
  when it gets darker because another line is marked. Movement is rounded to whole pixels, so after the
  typing the picture is byte-identical to a window without typing; a test checks that.

## Showing code

- **Letter grid.** `code.rs` lays out every letter on its own, on a grid as wide as one monospace letter.
  So the font never joins `--` or `://` into one sign, and a typed line can't shift.
- **Colors.** `syntax.rs` uses [syntect](https://github.com/trishume/syntect) with the language rules and
  themes of [bat](https://github.com/sharkdp/bat) (crate `two-face`). Two files are our own, in
  `assets/syntax/`: the tokyonight theme, adjusted to what Neovim shows, and the rules for configs where
  each line starts with a command (tmux, Sway, Ghostty, kitty). The whole file is colored first, then the
  shown lines are cut out of it, so a part of a file has the right colors too.
- **Unknown files** stay plain text; coloring never fails a render.

## Showing pictures

- **Reading.** `picture.rs` reads only the size of a file when the scenes are built, and its pixels when
  the sprite of a scene is drawn. They are not kept, so many large photos need little memory. `motion
  check` reads every file completely.
- **Scaling.** A picture is scaled once, from its own pixels to the final ones (Lanczos-3), and its edges
  are rounded to whole pixels. One that is shown at its own size is copied byte for byte; a test checks
  that.
- **Photos** are turned by the note of the camera (EXIF) and converted to sRGB when they have another
  color profile.
- **SVG** is drawn by [resvg](https://github.com/linebender/resvg) at the final size. Its text uses the
  built-in fonts first, then those of the computer. A missing font is replaced by Inter and noted for
  `motion check`.

## Captions

- **Groups.** `captions.rs` puts the words together: up to `words` of them and 7 letters for each, and a
  comma or the end of a sentence ends a group. The last word of a sentence joins the group before it when
  there is space, so it doesn't stand alone.
- **One element for each spoken word** holds the whole group in white, with that word in color, and is
  there exactly from the word's start to the next one. A line is shaped as a whole, so the letters stay
  where they are when the color changes.

## Matching Chrome

The old videos were rendered by Chrome. To make new clips indistinguishable, several of Chrome's
(Blink/Skia) behaviors are reproduced. They were fitted against the old 4K renders and a lossless
Chrome screenshot:

- **Text metrics.** Ascent and descent are rounded at the CSS font size, the half-leading is floored
  and baselines are snapped to whole CSS pixels. Inter gets a one-pixel descent/ascent adjustment at
  2× scale. Text is shaped across color spans and whole lines.
- **Dashed borders.** Blink's dash pattern: dash 2w, gap 1w, with the gap adjusted to fit the closed
  path evenly, starting at the top-left and going clockwise.
- **Background.** Skia's 8×8 ordered dither on the gradient, an 8-bit pre-multiplied grid with
  truncating compositing, and the glow as a dithered layer composited at its sub-pixel position.
- **Fallback glyphs.** Arrows come from Inter 4.1 and the block cursor `▌` from Liberation Sans,
  as they did in Chrome.

The details are documented in comments in `text.rs`, `scene.rs` and `background.rs`.

## The intro

`motion intro` is a port of the original `intro.html` animation (the page that `render_seg.js` drove
through Chrome): the same easing functions, timings and the same seeded particle generator, in f64
like JavaScript. Every element is drawn per frame: the stage background (the same code as the
scenes, with the intro's gradient center, grid mask and glow), the search bar, the lens with its
drop-shadow glow, the reveal disc, 38 particles, the logo (Skia-style mipmaps, then bilinear) and
the typed tagline.

It was matched against 60 lossless 4K frames captured from the original page in Chrome, plus the
same frames with transparency. Along the way some Chrome rules were measured and reproduced:

- boxes are laid out in CSS pixels at 1/64 px precision, and each box's left and right edges
  snap to whole CSS pixels;
- the glyph advances of the intro's JetBrains Mono are rounded down to whole device pixels, and
  inline-block carets snap in CSS pixels;
- `filter: drop-shadow()` uses its length as the standard deviation (box-shadow uses half);
- image boxes snap to device pixels before their transform.

Positions, sizes, timing and glows match. What still differs is ±1–4 levels in the background
gradients (Chrome rasterizes in 256 px tiles) and anti-aliasing on text and logo edges, which comes
from Chrome's own rasterizer. Measured over the reference set: about 50–56 dB PSNR per frame during
the build, 41–48 dB while the logo is scaling.

## Scene files

- **One model, three syntaxes.** `scenefile/model.rs` defines the file as serde types. YAML
  (serde_norway), TOML (toml) and RON (ron) all deserialize into it.
- **Strict parsing.** `deny_unknown_fields` everywhere. Errors keep the parser's line and column,
  and `scenefile/mod.rs` adds "did you mean" suggestions based on edit distance.
- **Expressions.** `scenefile/expr.rs` is a small recursive-descent evaluator. Variables are
  resolved lazily, so their order doesn't matter, and loops are detected.
- **Schema.** `schemars` derives the JSON Schema from the same model. `motion schema` prints it, and
  a test fails if `scene.schema.json` is out of date. `motion elements` also reads it.
- **Text that doesn't fit.** `scenefile/fit.rs` compares what each element draws with its box, its `w`, the
  picture and the boxes below it. `motion check` loads the file at both scales for this, because small
  letters are rounded to whole pixels at 1080p and are a little wider or narrower there than in 4K.
- **Runtime state.** The theme (palette), the extra color names, the canvas size and the fonts are
  set once per loaded file, so watch mode can reload a changed file, fonts included.

## Encoders and outputs

- `output.rs` turns each frame into I420 (BT.601 limited range) for H.264, or into un-premultiplied
  RGBA for alpha formats, and hands it to a **sink**: an ffmpeg pipe, x264, OpenH264 or PNG files.
- **ProRes** is written by ffmpeg's `prores_ks` with a fixed quantizer (`-q:v 1`). Its default tries many
  quantizers for every slice to reach a bit rate. For motion's pictures that ended at the same quantizer,
  but took 3 to 4 times as long.
- **x264** is built from the vendored source by `build.rs` (configure + make, with nasm when
  available) and called through a small C shim, so the Rust code needs no knowledge of x264's
  struct layouts.
- **OpenH264** comes from the `openh264` crate, compiled from source. Its Annex-B output is
  converted to length-prefixed MP4 samples, with SPS/PPS moved into `avcC`.
- **`mp4mux.rs`** writes `ftyp`, `moov` (first, for faststart) and a 64-bit `mdat`. Samples are
  spooled to a temporary file while encoding. It also writes an edit list that hides the B-frame
  delay, and an `nclx` color box.

## Reading recordings

`motion frame` reads the recording with ffmpeg when it is installed. Otherwise
[`mp4read.rs`](../template/src/mp4read.rs) parses the MP4/MOV sample tables (stts, ctts, stsc,
stco/co64, stss, edit list, avcC, colr), and OpenH264's decoder turns the samples into pictures,
B-frames included. The pictures are converted to RGB with the file's colour matrix (BT.709 for
untagged HD), and scaled with Lanczos-3 (`fast_image_resize`). Each output frame takes the latest
picture shown at that time, like ffmpeg's `fps` filter. The two decoders give the same picture to
within about 47–49 dB.

## Regression check

The rendering is deterministic, so any change that is not meant to alter the pictures can be checked
byte for byte with [`template/tools/golden.sh`](../template/tools/golden.sh):

```bash
cd template
cargo build --release && tools/golden.sh render target/release/motion /tmp/before
# ... make your change ...
cargo build --release && tools/golden.sh render target/release/motion /tmp/after
tools/golden.sh compare /tmp/before /tmp/after        # must print "0 of 218 stills differ"
SCALE=2 tools/golden.sh render ...                    # the same at 4K
```

It renders every scene of `scenes/*.yaml` at 6 moments. Every refactor of `motion` so far kept all
stills byte-identical.
