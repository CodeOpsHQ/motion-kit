// SPDX-License-Identifier: MIT
//! Scene building blocks (`txt`, `node`, `arrow`, …), ported from the original engine.html helpers.
//! Scene files (src/scenefile) call these; options use a chainable builder `o().size(56).at(1.6).left()`.
#![allow(dead_code)]
use crate::fonts::Family;
use crate::paint::*;
use crate::picture::Picture;
use crate::scene::*;
use crate::text::{Flow, Item, Layout, TStyle, glyph_paths, layout, parse};
use crate::theme::{WindowColors, canvas, theme};
use std::fmt::Display;
use std::sync::Arc;
use tiny_skia::{PathBuilder, Transform};

/// Anything usable as a number in scene code (so `160`, `1.5` and computed `f32`s all work).
pub trait N: Copy {
    fn f(self) -> f32;
}
macro_rules! impl_n { ($($t:ty),*) => { $(impl N for $t { fn f(self) -> f32 { self as f32 } })* } }
impl_n!(i32, i64, u32, u64, usize, f32, f64);

/// Options for every helper. Unset fields fall back to the same defaults as engine.html.
#[derive(Clone, Default)]
pub struct O {
    pub size: Option<f32>,
    pub weight: Option<u16>,
    pub mono: bool,
    pub color: Option<Rgba>,
    pub w: Option<f32>,
    pub center: bool,
    pub ls: Option<f32>,
    pub lh: Option<f32>,
    pub nowrap: bool,
    pub tin: Option<f32>,
    pub anim: Option<AnimKind>,
    pub dur: Option<f32>,
    pub out: Option<f32>,
    pub tsize: Option<f32>,
    pub tcolor: Option<Rgba>,
    pub ssize: Option<f32>,
    pub dashed: bool,
    pub glow: bool,
    pub fill: bool,
    pub bg: Option<Rgba>,
    pub s: Option<f32>,
    pub x: Option<f32>,
    pub y: Option<f32>,
    pub width: Option<f32>,
    pub text_stroke: Option<(f32, Rgba)>,
    pub text_glow: Option<(f32, Rgba)>,
    pub border: Option<(f32, Rgba)>,
    pub radius: Option<f32>,
    pub shadows: Vec<Shadow>,
}

pub fn o() -> O {
    O::default()
}

impl O {
    /// Font size in px.
    pub fn size(mut self, v: impl N) -> O {
        self.size = Some(v.f());
        self
    }
    pub fn weight(mut self, v: u16) -> O {
        self.weight = Some(v);
        self
    }
    /// JetBrains Mono instead of Inter.
    pub fn mono(mut self) -> O {
        self.mono = true;
        self
    }
    pub fn color(mut self, c: Rgba) -> O {
        self.color = Some(c);
        self
    }
    /// Box width (text wraps / centers inside it).
    pub fn w(mut self, v: impl N) -> O {
        self.w = Some(v.f());
        self
    }
    /// `align: 'center'` for text, `center: true` for codebox.
    pub fn center(mut self) -> O {
        self.center = true;
        self
    }
    /// Letter spacing in px.
    pub fn ls(mut self, v: impl N) -> O {
        self.ls = Some(v.f());
        self
    }
    /// Line height multiplier.
    pub fn lh(mut self, v: impl N) -> O {
        self.lh = Some(v.f());
        self
    }
    pub fn nowrap(mut self) -> O {
        self.nowrap = true;
        self
    }
    /// `in:` — appear this many seconds into the clip.
    pub fn at(mut self, t: impl N) -> O {
        self.tin = Some(t.f());
        self
    }
    pub fn up(mut self) -> O {
        self.anim = Some(AnimKind::Up);
        self
    }
    pub fn left(mut self) -> O {
        self.anim = Some(AnimKind::Left);
        self
    }
    pub fn pop(mut self) -> O {
        self.anim = Some(AnimKind::Pop);
        self
    }
    pub fn fade(mut self) -> O {
        self.anim = Some(AnimKind::Fade);
        self
    }
    /// Typing effect: reveal left to right.
    pub fn wipe(mut self) -> O {
        self.anim = Some(AnimKind::Wipe);
        self
    }
    pub fn spin(mut self) -> O {
        self.anim = Some(AnimKind::Spin);
        self
    }
    /// Animation duration (default 0.6 s).
    pub fn dur(mut self, v: impl N) -> O {
        self.dur = Some(v.f());
        self
    }
    /// Fade out at this time.
    pub fn out(mut self, v: impl N) -> O {
        self.out = Some(v.f());
        self
    }
    pub fn tsize(mut self, v: impl N) -> O {
        self.tsize = Some(v.f());
        self
    }
    pub fn tcolor(mut self, c: Rgba) -> O {
        self.tcolor = Some(c);
        self
    }
    pub fn ssize(mut self, v: impl N) -> O {
        self.ssize = Some(v.f());
        self
    }
    pub fn dashed(mut self) -> O {
        self.dashed = true;
        self
    }
    pub fn glow(mut self) -> O {
        self.glow = true;
        self
    }
    /// Filled chip instead of outlined.
    pub fn fill(mut self) -> O {
        self.fill = true;
        self
    }
    pub fn bg(mut self, c: Rgba) -> O {
        self.bg = Some(c);
        self
    }
    /// Size of `num` circles.
    pub fn s(mut self, v: impl N) -> O {
        self.s = Some(v.f());
        self
    }
    pub fn x(mut self, v: impl N) -> O {
        self.x = Some(v.f());
        self
    }
    pub fn y(mut self, v: impl N) -> O {
        self.y = Some(v.f());
        self
    }
    /// Stroke width for arrows / lines.
    pub fn width(mut self, v: impl N) -> O {
        self.width = Some(v.f());
        self
    }
    /// `-webkit-text-stroke: w color` (use with `.color(TRANSPARENT)` for outlined text).
    pub fn text_stroke(mut self, w: impl N, c: Rgba) -> O {
        self.text_stroke = Some((w.f(), c));
        self
    }
    /// `text-shadow: 0 0 blur color`.
    pub fn text_glow(mut self, blur: impl N, c: Rgba) -> O {
        self.text_glow = Some((blur.f(), c));
        self
    }
    pub fn border(mut self, w: impl N, c: Rgba) -> O {
        self.border = Some((w.f(), c));
        self
    }
    pub fn radius(mut self, v: impl N) -> O {
        self.radius = Some(v.f());
        self
    }
    /// Add a box-shadow (call several times for several shadows, first = on top).
    pub fn shadow(mut self, dx: impl N, dy: impl N, blur: impl N, spread: impl N, c: Rgba) -> O {
        self.shadows.push(shadow(dx.f(), dy.f(), blur.f(), spread.f(), c));
        self
    }

    fn anim_with(&self, default: AnimKind, dur: f32) -> Option<Anim> {
        let (kind, dur) = (self.anim.unwrap_or(default), self.dur.unwrap_or(dur));
        match self.tin {
            Some(tin) => Some(Anim { tin, kind, dur, out: self.out }),
            // no entrance, but a spinner still turns and `out` still ends the element
            None if kind == AnimKind::Spin => Some(Anim { tin: Anim::BEFORE, kind, dur, out: self.out }),
            None => self.out.map(Anim::leaving),
        }
    }
    fn a(&self) -> Option<Anim> {
        self.anim_with(AnimKind::Up, 0.6)
    }
}

// ------------------------------------------------------------------ text plumbing

/// One line, as wide as the text needs.
pub const FREE: Flow = Flow { width: None, avail: f32::INFINITY, nowrap: true, center: false };

fn lay(markup: &str, st: TStyle, flow: Flow) -> Layout {
    layout(&parse(markup, &st), &st, &flow)
}

fn glyphs(l: &Layout, x: f32, y: f32, tag: u8, o: &O) -> Prim {
    Prim::Glyphs { fills: glyph_paths(l, x, y, tag), stroke: o.text_stroke, glow: o.text_glow }
}

pub fn plain(l: &Layout, x: f32, y: f32) -> Prim {
    Prim::Glyphs { fills: glyph_paths(l, x, y, 0), stroke: None, glow: None }
}

pub fn boxp(r: R, radius: f32, bg: Option<Rgba>, border: Option<(f32, Rgba)>, dashed: bool, shadows: Vec<Shadow>) -> Prim {
    Prim::Box { rect: r, radii: [radius; 4], bg, border, dashed, shadows }
}

// ------------------------------------------------------------------ helpers

/// Text at (x, y). Defaults: Inter 700, 48 px, white, line-height 1.15.
pub fn txt(x: impl N, y: impl N, s: &str, o: O) -> Els {
    let (x, y) = (x.f(), y.f());
    let fam = if o.mono { Family::Mono } else { Family::Inter };
    let mut st = TStyle::new(fam, o.weight.unwrap_or(700), o.size.unwrap_or(48.0), o.color.unwrap_or(theme().w));
    st.ls = o.ls.unwrap_or(0.0);
    st.lh = Some(o.lh.unwrap_or(1.15));
    let flow = || Flow { width: o.w, avail: canvas().0 - x, nowrap: o.nowrap, center: o.center };
    let a = o.a();
    // `<span data-anim="dots"></span>`: cycle ".", "..", "..." three times per second
    const DOTS: &str = "data-anim=\"dots\"></span>";
    if s.contains(DOTS) {
        let mut variants = vec![];
        let mut bbox = R::default();
        for n in 1..=3 {
            // engine.html pads to 3 chars with spaces; the reference renders show Chrome keeping
            // all of them when centering (the line width never changes), so pad with &nbsp;.
            let pad = "&nbsp;".repeat(3 - n);
            let m = s.replace(DOTS, &format!("data-anim=\"dots\">{}{pad}</span>", ".".repeat(n)));
            let l = lay(&m, st, flow());
            if n == 1 {
                bbox = R::new(x, y, l.w, l.h);
            }
            variants.push(vec![glyphs(&l, x, y, 0, &o)]);
        }
        return El { content: Content::Variants(variants), bbox, anim: a, origin_left: false, parent: None, track: None }.into();
    }
    let l = lay(s, st, flow());
    let bbox = R::new(x, y, l.w, l.h);
    let mut els: Els = El::new(vec![glyphs(&l, x, y, 0, &o)], bbox).anim(a).into();
    // `<span data-anim="blink">`: nested element that blinks inside the parent's animation
    if let Some(g) = l.glyphs.iter().find(|g| g.tag == 1) {
        let blink = Anim { tin: g.tag_in, kind: AnimKind::Blink, dur: 0.6, out: None };
        els += El { content: Content::Prims(vec![glyphs(&l, x, y, 1, &o)]), bbox, anim: Some(blink), origin_left: false, parent: Some(1), track: None }.into();
    }
    els
}

/// Top-left section label, e.g. `03 · FIXING THE FRICTION`.
pub fn label(s: &str) -> Els {
    let mut st = TStyle::new(Family::Mono, 700, 26.0, theme().g);
    st.ls = 3.0;
    let l = lay(s, st, Flow { width: None, avail: canvas().0 - 80.0, nowrap: false, center: false });
    El::new(vec![plain(&l, 80.0, 52.0)], R::new(80.0, 52.0, l.w, l.h)).into()
}

/// Headline. Defaults: (80, 100), 76 px, weight 900, appears at 0.15 s.
pub fn title(s: &str, opt: O) -> Els {
    let mut t = o().size(opt.size.unwrap_or(76.0)).weight(900).ls(-1.5).at(opt.tin.unwrap_or(0.15)).up();
    t.w = opt.w;
    t.center = opt.center;
    t.color = opt.color;
    txt(opt.x.unwrap_or(80.0), opt.y.unwrap_or(100.0), s, t)
}

/// Rounded diagram box with a mono title and optional subtitle.
#[allow(clippy::too_many_arguments)]
pub fn node(x: impl N, y: impl N, w: impl N, h: impl N, t: &str, s: &str, color: Rgba, o: O) -> Els {
    let (x, y, w, h) = (x.f(), y.f(), w.f(), h.f());
    let mut shadows = vec![];
    if o.glow {
        shadows.push(shadow(0.0, 0.0, 40.0, 0.0, color.alpha(0x55 as f32 / 255.0)));
    }
    shadows.push(shadow(0.0, 18.0, 50.0, 0.0, rgba(0, 0, 0, 0.5)));
    let mut prims = vec![boxp(R::new(x, y, w, h), 20.0, Some(rgba(10, 16, 32, 0.92)), Some((3.0, color)), o.dashed, shadows)];
    let (cx, cy, cw, ch) = (x + 19.0, y + 13.0, w - 38.0, h - 26.0);
    let flow = || Flow { width: None, avail: cw, nowrap: false, center: true };
    let tl = lay(t, TStyle::new(Family::Mono, 800, o.tsize.unwrap_or(40.0), o.tcolor.unwrap_or(theme().w)), flow());
    let sl = (!s.is_empty()).then(|| lay(s, TStyle::new(Family::Inter, 600, o.ssize.unwrap_or(26.0), theme().gr), flow()));
    let total = tl.h + sl.as_ref().map_or(0.0, |l| 8.0 + l.h);
    let top = cy + (ch - total) / 2.0;
    prims.push(plain(&tl, cx + (cw - tl.w) / 2.0, top));
    if let Some(sl) = &sl {
        prims.push(plain(sl, cx + (cw - sl.w) / 2.0, top + tl.h + 8.0));
    }
    El::new(prims, R::new(x, y, w, h)).anim(o.a()).into()
}

/// Empty card (rounded panel with shadow). `o.bg` overrides the background.
pub fn card(x: impl N, y: impl N, w: impl N, h: impl N, color: Rgba, o: O) -> Els {
    let r = R::new(x.f(), y.f(), w.f(), h.f());
    let bg = o.bg.unwrap_or(rgba(10, 16, 32, 0.9));
    El::new(vec![boxp(r, 24.0, Some(bg), Some((3.0, color)), false, vec![shadow(0.0, 24.0, 70.0, 0.0, rgba(0, 0, 0, 0.55))])], r)
        .anim(o.a())
        .into()
}

/// Pill badge. `o.fill()` for a solid chip, `o.w` for a fixed width, `o.size` for the font size.
pub fn chip(x: impl N, y: impl N, h: impl N, s: &str, color: Rgba, o: O) -> Els {
    let (x, y, h) = (x.f(), y.f(), h.f());
    let mut st = TStyle::new(Family::Mono, 800, o.size.unwrap_or(30.0), if o.fill { hex(0x06120C) } else { color });
    st.ls = 1.0;
    let l = lay(s, st, Flow { width: None, avail: canvas().0 - x, nowrap: false, center: true });
    let bw = if o.fill { 0.0 } else { 3.0 };
    let w = o.w.unwrap_or(l.w + 52.0 + 2.0 * bw);
    let (bg, border) = if o.fill { (color, None) } else { (rgba(6, 10, 20, 0.85), Some((bw, color))) };
    let cw = w - 2.0 * bw - 52.0;
    let tx = x + bw + 26.0 + (cw - l.w) / 2.0;
    let ty = y + bw + (h - 2.0 * bw - l.h) / 2.0;
    let r = R::new(x, y, w, h);
    El::new(vec![boxp(r, 999.0, Some(bg), border, false, vec![]), plain(&l, tx, ty)], r).anim(o.a()).into()
}

/// Split markup into the children of a flex container: each top-level `<span>` and each text run
/// becomes its own flex item.
fn flex_items(markup: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut i = 0;
    while i < markup.len() {
        let rest = &markup[i..];
        let end = if rest.starts_with("<span") {
            let mut depth = 0;
            let mut j = 0;
            loop {
                let Some(k) = rest[j..].find('<') else { break rest.len() };
                let at = j + k;
                if rest[at..].starts_with("</span>") {
                    depth -= 1;
                    j = at + 7;
                    if depth == 0 {
                        break j;
                    }
                } else {
                    if rest[at..].starts_with("<span") {
                        depth += 1;
                    }
                    j = at + 1;
                }
            }
        } else {
            rest.find("<span").unwrap_or(rest.len())
        };
        out.push(&rest[..end.max(1)]);
        i += end.max(1);
    }
    out
}

/// The width of one space in this style.
fn space_w(st: TStyle) -> f32 {
    layout(&[Item::Text("\u{a0}".into(), st)], &st, &FREE).w
}

/// Terminal / code line box. Defaults: 48 px JetBrains Mono, left aligned (`o.center()` to center).
///
/// A row (`display:flex; align-items:center; padding:0 36px`): every top-level span is laid out on
/// its own and centered vertically on its own, so small and big text can share a line. CSS drops
/// the spaces between the parts of such a row; here they are kept, one for each run of spaces as in
/// normal text, so `<span>$</span> podman ps` looks the way it is written.
pub fn codebox(x: impl N, y: impl N, w: impl N, h: impl N, inner: &str, o: O) -> Els {
    let (x, y, w, h) = (x.f(), y.f(), w.f(), h.f());
    let st = TStyle::new(Family::Mono, 700, o.size.unwrap_or(48.0), theme().w);
    let blank = |c: char| matches!(c, ' ' | '\n' | '\t' | '\r');
    let mut parts: Vec<(f32, Layout)> = vec![]; // the space before a part, the part
    let mut gap: Option<TStyle> = None; // the style of the space waiting to be placed
    for m in flex_items(inner) {
        let parsed = parse(m, &st);
        let texts: Vec<(&str, TStyle)> = parsed.iter().filter_map(|it| if let Item::Text(s, st) = it { Some((s.as_str(), *st)) } else { None }).collect();
        let (Some(first), Some(last)) = (texts.first(), texts.last()) else { continue };
        if first.0.starts_with(blank) {
            gap = gap.or(Some(first.1));
        }
        if texts.iter().all(|t| t.0.chars().all(blank)) {
            continue;
        }
        // a blockified span uses its own font for the line strut
        let own = if m.starts_with("<span") { first.1 } else { st };
        let before = gap.filter(|_| !parts.is_empty()).map_or(0.0, space_w);
        parts.push((before, layout(&parsed, &own, &FREE)));
        gap = last.0.ends_with(blank).then_some(last.1);
    }
    let total: f32 = parts.iter().map(|(before, l)| before + l.w).sum();
    let cw = w - 6.0 - 72.0;
    let mut tx = if o.center { x + 39.0 + (cw - total) / 2.0 } else { x + 39.0 };
    let r = R::new(x, y, w, h);
    let border = (3.0, o.color.unwrap_or(theme().line));
    let mut prims = vec![boxp(r, 18.0, Some(rgba(6, 10, 20, 0.95)), Some(border), false, vec![])];
    for (before, l) in &parts {
        tx += before;
        prims.push(plain(l, tx, y + 3.0 + (h - 6.0 - l.h) / 2.0));
        tx += l.w;
    }
    El::new(prims, r).anim(o.a()).into()
}

/// Signs that are small next to a letter: on a key of their own they are drawn bigger.
const SMALL_SIGNS: &str = "`'\",.;:*^~";

/// Keyboard keys in a panel, with a text after them: `[Ctrl] [B]  my prefix`. All widths come from
/// the text. `o.x` is the left edge (default: centered in the picture), `o.size` the font size
/// (default 44; everything grows with it). With `o.tin` the panel pops in, then key after key, then
/// the text fades in. Key names are plain text, so `<C-b>` needs no escaping; the text is markup.
///
/// Everything is solid: editors that mix half-transparent colors in linear light let a bright
/// recording shine through a "94 %" panel.
pub fn keys(y: impl N, names: &[String], text: &str, color: Rgba, o: O) -> Els {
    let y = y.f();
    let size = o.size.unwrap_or(44.0);
    let k = size / 44.0;
    let (key_h, panel_h) = ((88.0 * k).round(), (128.0 * k).round());
    let (pad, gap, line) = ((26.0 * k).round(), (14.0 * k).round(), (3.0 * k).max(2.0));
    let mid = y + panel_h / 2.0;
    let caps: Vec<(f32, TStyle, Layout)> = names
        .iter()
        .map(|n| {
            let small = n.chars().count() == 1 && n.contains(|c| SMALL_SIGNS.contains(c));
            let st = TStyle::new(Family::Mono, 800, if small { size * 64.0 / 44.0 } else { size }, theme().w);
            let l = layout(&[Item::Text(n.clone(), st)], &st, &FREE);
            ((l.w + key_h / 2.0).round().max(key_h), st, l)
        })
        .collect();
    let st = TStyle::new(Family::Inter, 700, size, color);
    let tail = (!text.is_empty()).then(|| lay(text, st, FREE));
    let keys_w: f32 = caps.iter().map(|c| c.0).sum::<f32>() + gap * (caps.len().max(1) - 1) as f32;
    let total = pad + keys_w + tail.as_ref().map_or(pad, |l| (30.0 * k).round() * 2.0 + l.w.ceil());
    let x = o.x.unwrap_or(((canvas().0 - total) / 2.0).round());
    let step = |after: f32, kind, dur| o.tin.map(|t| Anim { tin: t + after, kind, dur, out: o.out }).or(o.out.map(Anim::leaving));

    let panel = R::new(x, y, total, panel_h);
    let mut els: Els = El::new(vec![boxp(panel, 24.0 * k, Some(hex(0x080C18)), Some((line, color)), false, vec![])], panel).anim(step(0.0, AnimKind::Pop, 0.3)).into();
    let mut cx = x + pad;
    for (i, (w, st, l)) in caps.iter().enumerate() {
        let r = R::new(cx, mid - key_h / 2.0, *w, key_h);
        let mut ty = caps_top(st, mid);
        if st.size > size {
            // a comma sits low and a backtick high: move them half the way to the middle of the key
            let ink = glyph_paths(l, 0.0, ty, 0).first().map_or(mid, |(p, _)| (p.bounds().top() + p.bounds().bottom()) / 2.0);
            ty += (mid - ink) / 2.0;
        }
        let prims = vec![boxp(r, 14.0 * k, Some(hex(0x24283B)), Some((line, hex(0x565F89))), false, vec![]), plain(l, cx + (w - l.w) / 2.0, ty)];
        els += El::new(prims, r).anim(step(0.05 + 0.12 * i as f32, AnimKind::Pop, 0.25)).into();
        cx += w + gap;
    }
    if let Some(l) = tail {
        let (tx, ty) = (cx - gap + (30.0 * k).round(), caps_top(&st, mid));
        els += El::new(vec![plain(&l, tx, ty)], R::new(tx, ty, l.w, l.h)).anim(step(0.1 + 0.12 * caps.len() as f32, AnimKind::Fade, 0.3)).into();
    }
    els
}

/// Top of a one-line text box whose capital letters are centered on `mid`.
fn caps_top(st: &TStyle, mid: f32) -> f32 {
    let l = layout(&[Item::Text("H".into(), *st)], st, &FREE);
    let base = l.glyphs.first().map_or(0.0, |g| g.y);
    let cap = glyph_paths(&l, 0.0, 0.0, 0).first().map_or(0.0, |(p, _)| p.bounds().height());
    mid + cap / 2.0 - base
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Check,
    Cross,
    Warn,
}

/// ✓ / ✗ / ⚠ icon, `s` px square.
pub fn icon(kind: Icon, x: impl N, y: impl N, s: impl N, o: O) -> Els {
    let (x, y, s) = (x.f(), y.f(), s.f());
    let k = s / 48.0;
    let tf = Transform::from_row(k, 0.0, 0.0, k, x, y);
    let fill = |p: Option<tiny_skia::Path>, c: Rgba| p.and_then(|p| p.transform(tf)).map(|path| Prim::Fill { path, color: c });
    let stroke = |p: Option<tiny_skia::Path>, c: Rgba, w: f32| p.and_then(|p| p.transform(tf)).map(|path| Prim::Stroke { path, color: c, width: w * k });
    let dark = hex(0x1A0B02);
    let prims: Vec<Prim> = match kind {
        Icon::Check => vec![
            fill(circle(24.0, 24.0, 22.0), theme().g),
            stroke(polyline(&[(13.0, 25.0), (20.5, 32.5), (35.0, 16.5)], false), hex(0x06120C), 5.5),
        ],
        Icon::Cross => {
            let mut pb = PathBuilder::new();
            pb.move_to(16.0, 16.0);
            pb.line_to(32.0, 32.0);
            pb.move_to(32.0, 16.0);
            pb.line_to(16.0, 32.0);
            vec![fill(circle(24.0, 24.0, 22.0), theme().o), stroke(pb.finish(), dark, 5.5)]
        }
        Icon::Warn => {
            let tri = polyline(&[(24.0, 4.0), (46.0, 43.0), (2.0, 43.0)], true);
            vec![
                fill(tri.clone(), theme().o),
                stroke(tri, dark, 2.0),
                fill(rrect(R::new(21.5, 16.0, 5.0, 15.0), [2.0; 4]), dark),
                fill(circle(24.0, 36.5, 3.0), dark),
            ]
        }
    }
    .into_iter()
    .flatten()
    .collect();
    El::new(prims, R::new(x, y, s, s)).anim(o.a()).into()
}

/// Numbered circle. `o.s` = diameter (default 84), `o.color` (default green).
pub fn num(x: impl N, y: impl N, n: impl Display, o: O) -> Els {
    let (x, y) = (x.f(), y.f());
    let s = o.s.unwrap_or(84.0);
    let color = o.color.unwrap_or(theme().g);
    let l = lay(&n.to_string(), TStyle::new(Family::Mono, 800, (s * 0.5).round(), color), Flow { width: None, avail: s - 8.0, nowrap: false, center: true });
    let r = R::new(x, y, s, s);
    let tx = x + 4.0 + (s - 8.0 - l.w) / 2.0;
    let ty = y + 4.0 + (s - 8.0 - l.h) / 2.0;
    El::new(vec![boxp(r, s / 2.0, Some(rgba(6, 10, 20, 0.8)), Some((4.0, color)), false, vec![]), plain(&l, tx, ty)], r).anim(o.a()).into()
}

/// Arrow along a polyline: the line draws itself, then the head fades in.
pub fn arrow_pts<P: N>(pts: &[[P; 2]], o: O) -> Els {
    let pts: Vec<(f32, f32)> = pts.iter().map(|p| (p[0].f(), p[1].f())).collect();
    let color = o.color.unwrap_or(theme().gr);
    let w = o.width.unwrap_or(5.0);
    let tin = o.tin.unwrap_or(0.0);
    let d = o.dur.unwrap_or(0.6);
    let n = pts.len();
    let ((x1, y1), (x2, y2)) = (pts[n - 2], pts[n - 1]);
    let ang = (y2 - y1).atan2(x2 - x1);
    let (l, hw) = (24.0, 13.0);
    let (bx, by) = (x2 - l * ang.cos(), y2 - l * ang.sin());
    let p1 = (bx + hw * ang.sin(), by - hw * ang.cos());
    let p2 = (bx - hw * ang.sin(), by + hw * ang.cos());
    let line_end = (x2 - (l - 4.0) * ang.cos(), y2 - (l - 4.0) * ang.sin());
    let mut line = pts[..n - 1].to_vec();
    line.push(line_end);
    let shaft = El {
        content: Content::Line { pts: line, color, width: w },
        bbox: R::default(),
        anim: Some(Anim { tin, kind: AnimKind::Draw, dur: d, out: None }),
        origin_left: false,
        parent: None,
        track: None,
    };
    let head_prims: Vec<Prim> = polyline(&[(x2, y2), p1, p2], true).map(|path| Prim::Fill { path, color }).into_iter().collect();
    let head = El::new(head_prims, R::default()).anim(Some(Anim { tin: tin + d * 0.85, kind: AnimKind::Fade, dur: 0.15, out: None }));
    Els(vec![shaft, head])
}

pub fn arrow(x1: impl N, y1: impl N, x2: impl N, y2: impl N, o: O) -> Els {
    arrow_pts(&[[x1.f(), y1.f()], [x2.f(), y2.f()]], o)
}

/// Polyline that draws itself (no head).
pub fn line_p<P: N>(pts: &[[P; 2]], o: O) -> Els {
    let pts: Vec<(f32, f32)> = pts.iter().map(|p| (p[0].f(), p[1].f())).collect();
    El {
        content: Content::Line { pts, color: o.color.unwrap_or(theme().gr), width: o.width.unwrap_or(5.0) },
        bbox: R::default(),
        anim: Some(Anim { tin: o.tin.unwrap_or(0.0), kind: AnimKind::Draw, dur: o.dur.unwrap_or(0.6), out: None }),
        origin_left: false,
        parent: None,
        track: None,
    }
    .into()
}

fn grow_el(prim: Prim, r: R, tin: f32, dur: f32) -> Els {
    El { content: Content::Prims(vec![prim]), bbox: r, anim: Some(Anim { tin, kind: AnimKind::Grow, dur, out: None }), origin_left: true, parent: None, track: None }
        .into()
}

/// Strike-through line that grows from the left.
pub fn strike(x: impl N, y: impl N, w: impl N, color: Rgba, o: O) -> Els {
    let r = R::new(x.f(), y.f(), w.f(), 8.0);
    let p = boxp(r, 4.0, Some(color), None, false, vec![shadow(0.0, 0.0, 0.0, 2.0, rgba(0, 0, 0, 0.6))]);
    grow_el(p, r, o.tin.unwrap_or(0.0), o.dur.unwrap_or(0.5))
}

/// Rounded bar that grows from the left.
pub fn bar(x: impl N, y: impl N, w: impl N, h: impl N, color: Rgba, o: O) -> Els {
    let r = R::new(x.f(), y.f(), w.f(), h.f());
    grow_el(boxp(r, r.h / 2.0, Some(color), None, false, vec![]), r, o.tin.unwrap_or(0.0), o.dur.unwrap_or(0.8))
}

/// Generic box (the raw `<div class="abs" style=…>` in engine.html):
/// `o.bg`, `o.border(w, c)`, `o.radius`, `o.dashed()`, `o.shadow(…)`, plus animation.
pub fn div(x: impl N, y: impl N, w: impl N, h: impl N, o: O) -> Els {
    let r = R::new(x.f(), y.f(), w.f(), h.f());
    El::new(vec![boxp(r, o.radius.unwrap_or(0.0), o.bg, o.border, o.dashed, o.shadows.clone())], r).anim(o.a()).into()
}

/// `part` of a picture in `r`. Takes `o.radius`, `o.border(w, c)`, `o.shadow(…)` and the animation.
pub fn image(pic: Arc<Picture>, part: R, r: R, hard: bool, o: O) -> Els {
    let radius = o.radius.unwrap_or(0.0);
    let mut prims = vec![];
    if !o.shadows.is_empty() {
        prims.push(boxp(r, radius, None, None, false, o.shadows.clone()));
    }
    // the border is drawn on the edge of the picture, which ends under the middle of it: no gap and no rim
    let under = o.border.map_or(0.0, |b| b.0 / 2.0);
    let (kx, ky) = (part.w / r.w, part.h / r.h);
    let seen = R::new(part.x + under * kx, part.y + under * ky, part.w - 2.0 * under * kx, part.h - 2.0 * under * ky);
    prims.push(Prim::Image { pic, part: seen, rect: r.inflate(-under), radius: (radius - under).max(0.0), hard });
    if o.border.is_some() {
        prims.push(boxp(r, radius, None, o.border, false, vec![]));
    }
    El::new(prims, r).anim(o.a()).into()
}

/// Card with a macOS-style title bar (traffic lights + file name), like the Quadlet file scene.
pub fn window_card(x: impl N, y: impl N, w: impl N, h: impl N, name: &str, o: O) -> Els {
    window_in(WindowColors::brand(), R::new(x.f(), y.f(), w.f(), h.f()), name, o)
}

pub fn window_in(c: WindowColors, r: R, name: &str, o: O) -> Els {
    let mut prims = vec![boxp(r, 24.0, Some(c.bg), Some((3.0, c.line)), false, vec![shadow(0.0, 24.0, 70.0, 0.0, rgba(0, 0, 0, 0.55))])];
    let bar = R::new(r.x + 3.0, r.y + 3.0, r.w - 6.0, 62.0);
    if let Some(path) = rrect(bar, [21.0, 21.0, 0.0, 0.0]) {
        prims.push(Prim::Fill { path, color: c.bar });
    }
    let cy = bar.y + 31.0;
    for (i, col) in [hex(0xFF5F57), hex(0xFEBC2E), hex(0x28C840)].into_iter().enumerate() {
        if let Some(path) = circle(bar.x + 24.0 + 8.0 + i as f32 * 28.0, cy, 8.0) {
            prims.push(Prim::Fill { path, color: col });
        }
    }
    let l = lay(name, TStyle::new(Family::Mono, 700, 28.0, c.title), Flow { width: None, avail: f32::INFINITY, nowrap: true, center: false });
    prims.push(plain(&l, bar.x + 24.0 + 3.0 * 16.0 + 2.0 * 12.0 + 12.0 + 22.0, cy - l.h / 2.0));
    El::new(prims, r).anim(o.a()).into()
}

/// Chapter title card (3.5 s).
pub fn chapter_card(n: u32, t: &str, sub: &str) -> (f32, Els) {
    let els = label(&format!("CHAPTER {n}"))
        + txt(160, 250, &format!("{n:02}"), o().size(230).weight(800).mono().color(TRANSPARENT).text_stroke(4, theme().g).at(0.05).left())
        + txt(160, 545, t, o().size(112).weight(900).ls(-2).at(0.3).up())
        + bar(165, 700, 760, 10, theme().g, o().at(0.6).dur(0.7))
        + txt(160, 745, sub, o().size(46).weight(600).color(theme().gr).at(0.9));
    (3.5, els)
}

/// Loading spinner (gray ring + green quarter arc), `s` px square. Pair it with the `spin` animation.
pub fn spinner(x: impl N, y: impl N, s: impl N, o: O) -> Els {
    let (x, y, s) = (x.f(), y.f(), s.f());
    let k = s / 120.0;
    let mut prims = vec![];
    if let Some(path) = circle(x + 60.0 * k, y + 60.0 * k, 48.0 * k) {
        prims.push(Prim::Stroke { path, color: hex(0x24324F), width: 12.0 * k });
    }
    // quarter arc from 12 o'clock to 3 o'clock
    let (cx, cy, rr) = (x + 60.0 * k, y + 60.0 * k, 48.0 * k);
    let kk = 0.552_284_8 * rr;
    let mut pb = PathBuilder::new();
    pb.move_to(cx, cy - rr);
    pb.cubic_to(cx + kk, cy - rr, cx + rr, cy - kk, cx + rr, cy);
    if let Some(path) = pb.finish() {
        prims.push(Prim::Stroke { path, color: theme().g, width: 12.0 * k });
    }
    El::new(prims, R::new(x, y, s, s)).anim(o.anim_with(AnimKind::Spin, 0.6)).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The picture of the elements of a scene file (YAML, one line) at `t`.
    fn picture(els: &str, t: f32) -> Vec<u8> {
        crate::fonts::init().unwrap();
        let src = format!("scenes: [{{ name: s, dur: 9, elements: [{els}] }}]");
        let dir = std::env::temp_dir().join(format!("motion-out-{}-{:?}", std::process::id(), std::thread::current().id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("p.svg"), r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect width="40" height="40" fill="#f00"/></svg>"##).unwrap();
        std::fs::write(dir.join("t.yaml"), src).unwrap();
        let els = crate::scenefile::load(&dir.join("t.yaml")).unwrap().scenes.remove(0).els;
        std::fs::remove_dir_all(&dir).unwrap();
        let mut frame = tiny_skia::Pixmap::new(1920, 1080).unwrap();
        crate::scene::Built::new(&els, 1.0).unwrap().render(&mut frame, t);
        frame.data().to_vec()
    }

    #[test]
    fn out_works_without_in() {
        let empty = picture("", 0.0);
        for (name, fields) in [
            ("text", "x: 100, y: 100, text: Hello"),
            ("text", "x: 100, y: 100, text: Hello, anim: wipe"),
            ("node", "x: 100, y: 100, w: 400, h: 200, title: Hello"),
            ("card", "x: 100, y: 100, w: 400, h: 200"),
            ("chip", "x: 100, y: 100, h: 60, text: Hello"),
            ("codebox", "x: 100, y: 100, w: 600, h: 90, text: ls"),
            ("code", "x: 100, y: 100, w: 900, title: t, lang: sh, text: ls, mark: [{ lines: 1, at: 0 }]"),
            ("keys", "y: 100, keys: [Ctrl, B], text: Hello"),
            ("icon", "x: 100, y: 100, kind: check"),
            ("box", "x: 100, y: 100, w: 400, h: 200, bg: g"),
            ("window", "x: 100, y: 100, w: 400, h: 200, title: Hello"),
            ("image", "x: 100, y: 100, w: 400, file: p.svg"),
        ] {
            let (always, ends) = (format!("{{ {name}: {{ {fields} }} }}"), format!("{{ {name}: {{ {fields}, out: 2 }} }}"));
            assert!(picture(&always, 0.0) != empty, "{name}");
            for t in [0.0, 1.0, 2.0] {
                assert!(picture(&ends, t) == picture(&always, t), "{name} is there at {t} s");
            }
            let going = picture(&ends, 2.1);
            assert!(going != empty && going != picture(&always, 2.1), "{name} fades");
            assert!(picture(&ends, 2.36) == empty, "{name} is gone");
        }
    }

    #[test]
    fn a_spinner_turns_without_in() {
        let (empty, spinner) = (picture("", 0.0), "{ spinner: { x: 100, y: 100 } }");
        assert!(picture(spinner, 0.0) != empty && picture(spinner, 0.0) != picture(spinner, 0.2));
        assert!(picture(spinner, 1.0) == picture("{ spinner: { x: 100, y: 100, in: 0 } }", 1.0));
        let ends = "{ spinner: { x: 100, y: 100, out: 2 } }";
        assert!(picture(ends, 1.0) == picture(spinner, 1.0) && picture(ends, 2.36) == empty);
    }

    #[test]
    fn chapter_numbers_have_two_digits() {
        crate::fonts::init().unwrap();
        let width = |n| chapter_card(n, "Title", "Sub").1.0[1].bbox.w;
        assert_eq!(width(1), width(10), "10 is as wide as 01, not 010");
        assert!(width(100) > width(10));
    }

    /// Left edge, right edge and number of glyph groups of the text in a code box.
    fn code(markup: &str) -> Vec<(i32, i32)> {
        let Content::Prims(prims) = &codebox(0, 0, 1900, 100, markup, o()).0[0].content else { panic!() };
        let fills = prims.iter().filter_map(|p| if let Prim::Glyphs { fills, .. } = p { Some(fills) } else { None }).flatten();
        fills.map(|(p, _)| ((p.bounds().left() * 10.0).round() as i32, (p.bounds().right() * 10.0).round() as i32)).collect()
    }

    #[test]
    fn codebox_keeps_spaces() {
        crate::fonts::init().unwrap();
        let (dollar, cmd) = (r#"<span class="g">$</span>"#, r#"<span class="o">podman ps</span>"#);
        let want = code(&format!("{dollar}&nbsp;{cmd}"));
        assert_eq!(want.len(), 2);
        assert_ne!(code(&format!("{dollar}{cmd}")), want, "no space where none is written");
        // one space, however it is written
        for s in [" ", "   ", "\n  "] {
            assert_eq!(code(&format!("{dollar}{s}{cmd}")), want, "{s:?}");
        }
        assert_eq!(code(&format!("  {dollar} {cmd} \n")), want, "spaces at the ends don't count");
        // the space can be in the text or inside a span
        let plain = code(&format!("{dollar}&nbsp;podman ps"));
        assert_eq!(code(&format!("{dollar} podman ps")), plain);
        assert_eq!(code(r#"<span class="g">$ </span>podman ps"#), plain);
        assert_eq!(code(r#"<span class="g">$ </span> <span class="o"> podman ps</span>"#), want, "three in a row are one");
        // a space in Inter is as wide as `&nbsp;` in Inter
        let inter = |s: &str| code(&format!(r#"{dollar}<span style="font-family:Inter;font-size:30px">{s}→ text</span>"#));
        assert_eq!(inter(" "), inter("&nbsp;"));
    }

    #[test]
    fn keys_fit_their_text() {
        crate::fonts::init().unwrap();
        let build = |names: &[&str], text: &str, o: O| keys(800, &names.iter().map(|s| s.to_string()).collect::<Vec<_>>(), text, theme().g, o).0;
        let els = build(&["Ctrl", "B"], "my prefix", o().at(0.1));
        let [panel, ctrl, b, text] = &els[..] else { panic!("a panel, two keys and a text, got {}", els.len()) };
        assert!((panel.bbox.x + panel.bbox.w / 2.0 - 960.0).abs() <= 1.0, "centered");
        assert_eq!((b.bbox.w, b.bbox.h), (88.0, 88.0), "a key with one letter is a square");
        assert!(ctrl.bbox.w > b.bbox.w && ctrl.bbox.right() < b.bbox.x && b.bbox.right() < text.bbox.x);
        let (left, right) = (ctrl.bbox.x - panel.bbox.x, panel.bbox.right() - text.bbox.right());
        assert!((left - 26.0).abs() < 1.0 && (right - 30.0).abs() <= 1.0, "{left} {right}");
        let at: Vec<f32> = els.iter().map(|e| e.anim.unwrap().tin).collect();
        assert!(at.is_sorted(), "{at:?}");

        let longer = build(&["Ctrl", "B"], "my prefix, twice", o());
        assert!(longer[0].bbox.w > panel.bbox.w && longer[0].anim.is_none());
        assert_eq!(build(&["Esc"], "", o()).len(), 2, "no text");
        assert_eq!(build(&["Esc"], "", o().x(60))[0].bbox.x, 60.0);
        let (small, angle) = (build(&["Esc"], "", o().size(22)), build(&["<C-b>"], "", o()));
        assert_eq!(small[0].bbox.h, 64.0);
        assert!(angle[1].bbox.w > 150.0, "a name in angle brackets is not markup");
    }
}
