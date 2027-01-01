// SPDX-License-Identifier: MIT
//! Scene building blocks (`txt`, `node`, `arrow`, …), ported from the original engine.html helpers.
//! Scene files (src/scenefile) call these; options use a chainable builder `o().size(56).at(1.6).left()`.
#![allow(dead_code)]
use crate::fonts::Family;
use crate::paint::*;
use crate::scene::*;
use crate::text::{Flow, Layout, TStyle, glyph_paths, layout, parse};
use crate::theme::{canvas, theme};
use std::fmt::Display;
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
        self.tin.map(|t| Anim { tin: t, kind: self.anim.unwrap_or(default), dur: self.dur.unwrap_or(dur), out: self.out })
    }
    fn a(&self) -> Option<Anim> {
        self.anim_with(AnimKind::Up, 0.6)
    }
}

// ------------------------------------------------------------------ text plumbing

fn lay(markup: &str, st: TStyle, flow: Flow) -> Layout {
    layout(&parse(markup, &st), &st, &flow)
}

fn glyphs(l: &Layout, x: f32, y: f32, tag: u8, o: &O) -> Prim {
    Prim::Glyphs { fills: glyph_paths(l, x, y, tag), stroke: o.text_stroke, glow: o.text_glow }
}

fn plain(l: &Layout, x: f32, y: f32) -> Prim {
    Prim::Glyphs { fills: glyph_paths(l, x, y, 0), stroke: None, glow: None }
}

fn boxp(r: R, radius: f32, bg: Option<Rgba>, border: Option<(f32, Rgba)>, dashed: bool, shadows: Vec<Shadow>) -> Prim {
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
        return El { content: Content::Variants(variants), bbox, anim: a, origin_left: false, parent: None }.into();
    }
    let l = lay(s, st, flow());
    let bbox = R::new(x, y, l.w, l.h);
    let mut els: Els = El::new(vec![glyphs(&l, x, y, 0, &o)], bbox).anim(a).into();
    // `<span data-anim="blink">`: nested element that blinks inside the parent's animation
    if let Some(g) = l.glyphs.iter().find(|g| g.tag == 1) {
        let blink = Anim { tin: g.tag_in, kind: AnimKind::Blink, dur: 0.6, out: None };
        els += El { content: Content::Prims(vec![glyphs(&l, x, y, 1, &o)]), bbox, anim: Some(blink), origin_left: false, parent: Some(1) }.into();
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

/// Terminal / code line box. Defaults: 48 px JetBrains Mono, left aligned (`o.center()` to center).
/// Split markup into the children of a flex container: each top-level `<span>` and each text run
/// becomes its own flex item (runs of plain collapsible whitespace are dropped, like in CSS).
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
        let item = &rest[..end.max(1)];
        if !item.chars().all(|c| c.is_ascii_whitespace()) {
            out.push(item);
        }
        i += end.max(1);
    }
    out
}

/// One-line code box (`display:flex; align-items:center; padding:0 36px`): every top-level span
/// is a separate flex item, vertically centered on its own.
pub fn codebox(x: impl N, y: impl N, w: impl N, h: impl N, inner: &str, o: O) -> Els {
    let (x, y, w, h) = (x.f(), y.f(), w.f(), h.f());
    let st = TStyle::new(Family::Mono, 700, o.size.unwrap_or(48.0), theme().w);
    let flow = || Flow { width: None, avail: f32::INFINITY, nowrap: true, center: false };
    let items: Vec<Layout> = flex_items(inner)
        .into_iter()
        .map(|m| {
            let parsed = parse(m, &st);
            // a blockified span uses its own font for the line strut
            let own = if m.starts_with("<span") {
                parsed.iter().find_map(|it| if let crate::text::Item::Text(_, s) = it { Some(*s) } else { None }).unwrap_or(st)
            } else {
                st
            };
            layout(&parsed, &own, &flow())
        })
        .collect();
    let total: f32 = items.iter().map(|l| l.w).sum();
    let cw = w - 6.0 - 72.0;
    let mut tx = if o.center { x + 39.0 + (cw - total) / 2.0 } else { x + 39.0 };
    let r = R::new(x, y, w, h);
    let border = (3.0, o.color.unwrap_or(theme().line));
    let mut prims = vec![boxp(r, 18.0, Some(rgba(6, 10, 20, 0.95)), Some(border), false, vec![])];
    for l in &items {
        prims.push(plain(l, tx, y + 3.0 + (h - 6.0 - l.h) / 2.0));
        tx += l.w;
    }
    El::new(prims, r).anim(o.a()).into()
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
    }
    .into()
}

fn grow_el(prim: Prim, r: R, tin: f32, dur: f32) -> Els {
    El { content: Content::Prims(vec![prim]), bbox: r, anim: Some(Anim { tin, kind: AnimKind::Grow, dur, out: None }), origin_left: true, parent: None }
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

/// Card with a macOS-style title bar (traffic lights + file name), like the Quadlet file scene.
pub fn window_card(x: impl N, y: impl N, w: impl N, h: impl N, name: &str, o: O) -> Els {
    let r = R::new(x.f(), y.f(), w.f(), h.f());
    let mut prims = vec![boxp(r, 24.0, Some(rgba(10, 16, 32, 0.9)), Some((3.0, theme().line)), false, vec![shadow(0.0, 24.0, 70.0, 0.0, rgba(0, 0, 0, 0.55))])];
    let bar = R::new(r.x + 3.0, r.y + 3.0, r.w - 6.0, 62.0);
    if let Some(path) = rrect(bar, [21.0, 21.0, 0.0, 0.0]) {
        prims.push(Prim::Fill { path, color: hex(0x121B33) });
    }
    let cy = bar.y + 31.0;
    for (i, col) in [hex(0xFF5F57), hex(0xFEBC2E), hex(0x28C840)].into_iter().enumerate() {
        if let Some(path) = circle(bar.x + 24.0 + 8.0 + i as f32 * 28.0, cy, 8.0) {
            prims.push(Prim::Fill { path, color: col });
        }
    }
    let l = lay(name, TStyle::new(Family::Mono, 700, 28.0, theme().gr), Flow { width: None, avail: f32::INFINITY, nowrap: true, center: false });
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
    #[test]
    fn chapter_numbers_have_two_digits() {
        crate::fonts::init().unwrap();
        let width = |n| chapter_card(n, "Title", "Sub").1.0[1].bbox.w;
        assert_eq!(width(1), width(10), "10 is as wide as 01, not 010");
        assert!(width(100) > width(10));
    }
}
