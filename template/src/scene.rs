// SPDX-License-Identifier: MIT
//! Scene model (elements, primitives, animations), sprite building and per-frame compositing.
//!
//! Each element is drawn once into its own sprite at output resolution. A frame is then just
//! the background plus every sprite composited with its animated opacity / transform / clip.
use crate::paint::*;
use crate::picture::Picture;
use rayon::prelude::*;
use std::ops::{Add, AddAssign};
use std::sync::Arc;
use tiny_skia::{FillRule, FilterQuality, LineCap, LineJoin, Mask, Paint, Path, PathBuilder, Pattern, Pixmap, Rect, SpreadMode, Stroke, StrokeDash, Transform};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimKind {
    Up,
    Left,
    Pop,
    Fade,
    Grow,
    Wipe,
    Draw,
    Blink,
    Spin,
}

#[derive(Clone, Copy, Debug)]
pub struct Anim {
    pub tin: f32,
    pub kind: AnimKind,
    pub dur: f32,
    pub out: Option<f32>,
}

impl Anim {
    /// A start long before the scene: the entrance is over in the first frame.
    pub const BEFORE: f32 = -1e6;

    /// For an element without a start time: it is there from the first frame and fades out at `out`.
    pub const fn leaving(out: f32) -> Anim {
        Anim { tin: Anim::BEFORE, kind: AnimKind::Fade, dur: 0.6, out: Some(out) }
    }
}

/// CSS box-shadow.
#[derive(Clone, Copy, Debug)]
pub struct Shadow {
    pub dx: f32,
    pub dy: f32,
    pub blur: f32,
    pub spread: f32,
    pub color: Rgba,
}

pub const fn shadow(dx: f32, dy: f32, blur: f32, spread: f32, color: Rgba) -> Shadow {
    Shadow { dx, dy, blur, spread, color }
}

#[derive(Clone, Debug)]
pub enum Prim {
    /// A CSS box: shadows (CSS order, first on top), background, border.
    Box { rect: R, radii: [f32; 4], bg: Option<Rgba>, border: Option<(f32, Rgba)>, dashed: bool, shadows: Vec<Shadow> },
    /// Text outlines, one path per color; optional -webkit-text-stroke and text-shadow glow.
    Glyphs { fills: Vec<(Path, Rgba)>, stroke: Option<(f32, Rgba)>, glow: Option<(f32, Rgba)> },
    Fill { path: Path, color: Rgba },
    /// Stroke with round caps and joins.
    Stroke { path: Path, color: Rgba, width: f32 },
    /// A part of a picture (in its own pixels) in a rounded rectangle.
    Image { pic: Arc<Picture>, part: R, rect: R, radius: f32, hard: bool },
}

impl Prim {
    fn bounds(&self) -> Option<R> {
        match self {
            Prim::Box { rect, shadows, border, .. } => {
                let mut b = *rect;
                for s in shadows {
                    b = b.union(rect.inflate(s.spread + s.blur * 1.6 + 1.0).offset(s.dx, s.dy));
                }
                let _ = border;
                Some(b)
            }
            Prim::Glyphs { fills, stroke, glow } => {
                let mut b: Option<R> = None;
                for (p, _) in fills {
                    let r = R::from_sk(p.bounds());
                    b = Some(b.map_or(r, |x| x.union(r)));
                }
                let pad = stroke.map_or(0.0, |s| s.0) + glow.map_or(0.0, |g| g.0 * 1.6) + 1.0;
                b.map(|r| r.inflate(pad))
            }
            Prim::Fill { path, .. } => Some(R::from_sk(path.bounds()).inflate(1.0)),
            Prim::Stroke { path, width, .. } => Some(R::from_sk(path.bounds()).inflate(width / 2.0 + 1.0)),
            Prim::Image { rect, .. } => Some(rect.inflate(1.0)),
        }
    }

    /// Only a picture can fail: its file may be broken.
    fn draw(&self, pix: &mut Pixmap, tf: Transform, s: f32) -> Result<(), String> {
        match self {
            Prim::Box { rect, radii, bg, border, dashed, shadows } => {
                let Some(shape) = rrect(*rect, *radii) else { return Ok(()) };
                for sh in shadows.iter().rev() {
                    let sr = radii.map(|r| if r > 0.0 { (r + sh.spread).max(0.0) } else { 0.0 });
                    if let Some(sp) = rrect(rect.inflate(sh.spread).offset(sh.dx, sh.dy), sr) {
                        blurred_fill(pix, &sp, Some(&shape), sh.blur / 2.0 * s, sh.color, tf);
                    }
                }
                if let Some(bg) = bg.filter(|c| c.visible()) {
                    pix.fill_path(&shape, &paint(bg), FillRule::Winding, tf, None);
                }
                if let Some((w, col)) = border.filter(|b| b.0 > 0.0 && b.1.visible()) {
                    if *dashed {
                        let r = R::new(rect.x + w / 2.0, rect.y + w / 2.0, rect.w - w, rect.h - w);
                        let cr = radii.map(|v| (v - w / 2.0).max(0.0));
                        if let Some(p) = rrect(r, cr) {
                            let len = 2.0 * (r.w + r.h) + (std::f32::consts::FRAC_PI_2 - 2.0) * cr.iter().sum::<f32>();
                            let dash = dash_pattern(len, w).and_then(|(d, g)| StrokeDash::new(vec![d, g], 0.0));
                            let stroke = Stroke { width: w, dash, ..Default::default() };
                            pix.stroke_path(&p, &paint(col), &stroke, tf, None);
                        }
                    } else if let Some(ring) = border_ring(*rect, *radii, w) {
                        pix.fill_path(&ring, &paint(col), FillRule::EvenOdd, tf, None);
                    }
                }
            }
            Prim::Glyphs { fills, stroke, glow } => {
                let combined = || {
                    let mut pb = PathBuilder::new();
                    for (p, _) in fills {
                        pb.push_path(p);
                    }
                    pb.finish()
                };
                if let Some((blur, col)) = glow
                    && let Some(all) = combined()
                {
                    blurred_fill(pix, &all, None, blur / 2.0 * s, *col, tf);
                }
                for (p, col) in fills.iter().filter(|f| f.1.visible()) {
                    pix.fill_path(p, &paint(*col), FillRule::Winding, tf, None);
                }
                if let Some((w, col)) = stroke {
                    let st = Stroke { width: *w, line_join: LineJoin::Miter, ..Default::default() };
                    for (p, _) in fills {
                        pix.stroke_path(p, &paint(*col), &st, tf, None);
                    }
                }
            }
            Prim::Fill { path, color } => pix.fill_path(path, &paint(*color), FillRule::Winding, tf, None),
            Prim::Stroke { path, color, width } => {
                let st = Stroke { width: *width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
                pix.stroke_path(path, &paint(*color), &st, tf, None);
            }
            Prim::Image { pic, part, rect, radius, hard } => {
                // on whole pixels, so a picture that is shown at its own size stays exactly as it is
                let (x0, y0) = ((rect.x * s + tf.tx).round(), (rect.y * s + tf.ty).round());
                let (w, h) = ((rect.right() * s + tf.tx).round() - x0, (rect.bottom() * s + tf.ty).round() - y0);
                let mut img = pic.draw(*part, w.max(1.0) as u32, h.max(1.0) as u32, *hard)?;
                if *radius > 0.0
                    && let Some(shape) = rrect(R::new(0.0, 0.0, w, h), [radius * s; 4])
                    && let Some(mut mask) = Mask::new(img.width(), img.height())
                {
                    mask.fill_path(&shape, FillRule::Winding, true, Transform::identity());
                    img.apply_mask(&mask);
                }
                blend_at(pix, &img, x0 as i32, y0 as i32, 1.0, None);
            }
        }
        Ok(())
    }
}

/// Chrome's dashed border (Blink `StrokeData::SetupPaintDashPathEffect`): dashes of 2w with gaps of
/// w (3w / 2w for borders under 3px), drawn along the border's center line as one closed path
/// starting at the top-left, with the gap stretched so a whole number of dashes fits.
fn dash_pattern(len: f32, w: f32) -> Option<(f32, f32)> {
    let (dash, gap) = if w >= 3.0 { (2.0 * w, w) } else { (3.0 * w, 2.0 * w) };
    if len <= 2.0 * dash {
        return None;
    }
    if len <= 2.0 * dash + gap {
        let m = len / (2.0 * dash + gap);
        return Some((dash * m, gap * m));
    }
    // SelectBestDashGap, closed path: as many gaps as dashes
    let n_min = ((len + gap) / (dash + gap)).floor();
    let n_max = n_min + 1.0;
    let g_min = (len - n_min * dash) / n_min;
    let g_max = (len - n_max * dash) / n_max;
    let g = if g_max <= 0.0 || (g_min - gap).abs() < (g_max - gap).abs() { g_min } else { g_max };
    Some((dash, g))
}

#[derive(Clone, Debug)]
pub enum Content {
    Prims(Vec<Prim>),
    /// Alternatives cycled 3× per second (the "rebooting..." dots).
    Variants(Vec<Vec<Prim>>),
    /// A polyline that draws itself (arrows).
    Line { pts: Vec<(f32, f32)>, color: Rgba, width: f32 },
}

/// What happens to a part of an element after it has appeared, besides its entrance animation: the
/// lines and the cursor of `code` are typed, move and fade with these, and `captions` come and go.
#[derive(Clone, Debug, Default)]
pub struct Track {
    /// The line in the file, for the messages of `motion check` (0 = not a line).
    pub line: usize,
    /// Opacity: (at, seconds, new opacity), in order of time. 1 before the first.
    pub fade: Vec<(f32, f32, f32)>,
    /// Room for new lines above: (at, seconds, height). Starts that much higher and moves down.
    pub room: Vec<(f32, f32, f32)>,
    /// Typing: (at, right edge of what is visible from then on). Nothing is visible before the first.
    pub typed: Vec<(f32, f32)>,
    /// Jumps: (at, x, y) from the place where it was drawn (the cursor).
    pub path: Vec<(f32, f32, f32)>,
    /// Only there from … to (not included).
    pub show: Option<(f32, f32)>,
}

impl Track {
    /// When the last change is done.
    pub fn end(&self) -> f32 {
        let typed = self.typed.last().map_or(0.0, |k| k.0);
        self.fade.iter().chain(&self.room).map(|k| k.0 + k.1).fold(typed, f32::max)
    }

    fn apply(&self, st: &mut St, b: R, t: f32, s: f32) {
        let mut op = if self.show.is_some_and(|(from, to)| t < from || t >= to) { 0.0 } else { 1.0 };
        for (at, dur, to) in &self.fade {
            if t >= *at {
                op += (to - op) * ease_out((t - at) / dur);
            }
        }
        st.op *= op;
        let (mut dx, mut dy) = (0.0, self.room.iter().map(|(at, dur, h)| h * (ease_out((t - at) / dur) - 1.0)).sum::<f32>());
        if let Some((_, x, y)) = self.path[..self.path.partition_point(|k| k.0 <= t)].last().or(self.path.first()) {
            dx += x;
            dy += y;
        }
        st.off = ((dx * s).round() as i32, (dy * s).round() as i32);
        match self.typed.partition_point(|k| k.0 <= t) {
            n if n == self.typed.len() => {}
            0 => st.op = 0.0,
            n => {
                let left = b.x - 20.0;
                let seen = R::new(left, b.y - 20.0, self.typed[n - 1].1 - left, b.h + 40.0);
                st.clip = Some(st.clip.map_or(seen, |c| c.cut(seen)));
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct El {
    pub content: Content,
    /// CSS border box: transform origin and wipe clip reference.
    pub bbox: R,
    pub anim: Option<Anim>,
    /// Transform origin at left-center instead of center (used by `grow`).
    pub origin_left: bool,
    /// Nested element: also apply the animation of the element this many places earlier.
    pub parent: Option<usize>,
    pub track: Option<Track>,
}

impl El {
    pub fn new(prims: Vec<Prim>, bbox: R) -> El {
        El { content: Content::Prims(prims), bbox, anim: None, origin_left: false, parent: None, track: None }
    }
    pub fn anim(mut self, a: Option<Anim>) -> El {
        self.anim = a;
        self
    }
}

/// A list of elements in paint order. `a + b` concatenates, like the HTML strings in engine.html.
#[derive(Clone, Debug, Default)]
pub struct Els(pub Vec<El>);

impl Els {
    pub fn new() -> Els {
        Els(vec![])
    }
}
impl From<El> for Els {
    fn from(e: El) -> Els {
        Els(vec![e])
    }
}
impl Add for Els {
    type Output = Els;
    fn add(mut self, o: Els) -> Els {
        self.0.extend(o.0);
        self
    }
}
impl AddAssign for Els {
    fn add_assign(&mut self, o: Els) {
        self.0.extend(o.0);
    }
}

pub struct Scene {
    pub name: String,
    pub dur: f32,
    pub els: Els,
}

impl Scene {
    pub fn pictures(&self) -> impl Iterator<Item = &Arc<Picture>> {
        let prims = self.els.0.iter().flat_map(|e| if let Content::Prims(p) = &e.content { p.as_slice() } else { &[] });
        prims.filter_map(|p| if let Prim::Image { pic, .. } = p { Some(pic) } else { None })
    }
}

// ---------------------------------------------------------------- runtime

struct Sprite {
    pix: Pixmap,
    ox: i32,
    oy: i32,
}

enum Draw {
    Sprites(Vec<Option<Sprite>>),
    Line { pts: Vec<(f32, f32)>, color: Rgba, width: f32 },
}

struct BEl {
    draw: Draw,
    bbox: R,
    anim: Option<Anim>,
    origin_left: bool,
    parent: Option<usize>,
    track: Option<Track>,
}

/// A scene with all sprites rendered at a given scale (1 = 1080p, 2 = 4K).
pub struct Built {
    els: Vec<BEl>,
    s: f32,
}

fn make_sprite(prims: &[Prim], s: f32) -> Result<Option<Sprite>, String> {
    let Some(b) = prims.iter().filter_map(|p| p.bounds()).reduce(R::union) else { return Ok(None) };
    let x0 = (b.x * s).floor() as i32 - 2;
    let y0 = (b.y * s).floor() as i32 - 2;
    let x1 = (b.right() * s).ceil() as i32 + 2;
    let y1 = (b.bottom() * s).ceil() as i32 + 2;
    let Some(mut pix) = Pixmap::new((x1 - x0).max(1) as u32, (y1 - y0).max(1) as u32) else { return Ok(None) };
    let tf = Transform::from_row(s, 0.0, 0.0, s, -x0 as f32, -y0 as f32);
    for p in prims {
        p.draw(&mut pix, tf, s)?;
    }
    Ok(Some(Sprite { pix, ox: x0, oy: y0 }))
}

#[derive(Clone, Copy)]
struct St {
    op: f32,
    tf: Transform,
    clip: Option<R>,
    draw_p: f32,
    /// Moved by this many whole pixels (so text stays as sharp as at rest).
    off: (i32, i32),
}

const fn clamp01(p: f32) -> f32 {
    if p < 0.0 {
        0.0
    } else if p > 1.0 {
        1.0
    } else {
        p
    }
}
fn ease_out(p: f32) -> f32 {
    1.0 - (1.0 - clamp01(p)).powi(3)
}
fn ease_back(p: f32) -> f32 {
    let p = clamp01(p);
    let (c1, c3) = (1.5, 2.5);
    1.0 + c3 * (p - 1.0).powi(3) + c1 * (p - 1.0).powi(2)
}

/// Direct port of `render(t)` in engine.html, for one element.
fn state(e: &BEl, t: f32, s: f32) -> St {
    let mut st = St { op: 1.0, tf: Transform::identity(), clip: None, draw_p: 1.0, off: (0, 0) };
    let Some(a) = e.anim else { return st };
    let raw = (t - a.tin) / a.dur;
    let out = a.out.map_or(1.0, |o| 1.0 - ease_out((t - o) / 0.35));
    let on = if t >= a.tin { 1.0 } else { 0.0 };
    let b = e.bbox;
    let (cx, cy) = ((b.x + b.w / 2.0) * s, (b.y + b.h / 2.0) * s);
    match a.kind {
        AnimKind::Draw => {
            st.draw_p = ease_out(raw);
            st.op = on * out;
        }
        AnimKind::Blink => {
            st.op = if t < a.tin || ((t - a.tin) * 2.0).floor() as i64 % 2 != 0 { 0.0 } else { 1.0 };
        }
        AnimKind::Spin => {
            st.tf = Transform::from_rotate_at(t * 300.0, cx, cy);
            st.op = on * out;
        }
        k => {
            let p = ease_out(raw);
            st.op = p;
            match k {
                AnimKind::Up => st.tf = Transform::from_translate(0.0, (1.0 - p) * 36.0 * s),
                AnimKind::Left => st.tf = Transform::from_translate(-(1.0 - p) * 50.0 * s, 0.0),
                AnimKind::Pop => {
                    let q = 0.82 + 0.18 * ease_back(raw);
                    st.tf = Transform::from_row(q, 0.0, 0.0, q, cx * (1.0 - q), cy * (1.0 - q));
                }
                AnimKind::Grow => {
                    let ox = if e.origin_left { b.x * s } else { cx };
                    st.tf = Transform::from_row(p, 0.0, 0.0, 1.0, ox * (1.0 - p), 0.0);
                    st.op = on;
                }
                AnimKind::Wipe => {
                    let q = clamp01(raw);
                    st.clip = Some(R::new(b.x - 20.0, b.y - 20.0, b.w * q + 20.0, b.h + 40.0));
                    st.op = on;
                }
                _ => {}
            }
            st.op *= out;
        }
    }
    st
}

impl Built {
    /// Fails when a picture can't be read.
    pub fn new(els: &Els, s: f32) -> anyhow::Result<Built> {
        let els: Result<Vec<BEl>, String> = els
            .0
            .par_iter()
            .enumerate()
            .map(|(i, e)| {
                Ok(BEl {
                    draw: match &e.content {
                        Content::Prims(p) => Draw::Sprites(vec![make_sprite(p, s)?]),
                        Content::Variants(v) => Draw::Sprites(v.iter().map(|p| make_sprite(p, s)).collect::<Result<_, _>>()?),
                        Content::Line { pts, color, width } => Draw::Line { pts: pts.clone(), color: *color, width: *width },
                    },
                    bbox: e.bbox,
                    anim: e.anim,
                    origin_left: e.origin_left,
                    parent: e.parent.map(|k| i - k),
                    track: e.track.clone(),
                })
            })
            .collect();
        Ok(Built { els: els.map_err(anyhow::Error::msg)?, s })
    }

    /// Composite all elements at time `t` onto `frame` (which already holds the background).
    pub fn render(&self, frame: &mut Pixmap, t: f32) {
        let s = self.s;
        let mut states: Vec<St> = Vec::with_capacity(self.els.len());
        for e in &self.els {
            let mut st = state(e, t, s);
            if let Some(track) = &e.track {
                track.apply(&mut st, e.bbox, t, s);
            }
            if let Some(p) = e.parent {
                let ps = states[p];
                st.op *= ps.op;
                st.tf = ps.tf.pre_concat(st.tf);
                if let (Some(c), Some(_)) = (ps.clip, &e.track) {
                    let c = c.offset(-st.off.0 as f32 / s, -st.off.1 as f32 / s);
                    st.clip = Some(st.clip.map_or(c, |own| own.cut(c)));
                }
            }
            states.push(st);
            if st.op <= 0.001 || st.draw_p <= 0.0 {
                continue;
            }
            match &e.draw {
                Draw::Sprites(v) => {
                    let i = if v.len() > 1 { ((t * 3.0).floor() as i64).rem_euclid(3) as usize % v.len() } else { 0 };
                    if let Some(sp) = &v[i] {
                        draw_sprite(frame, sp, &st, s);
                    }
                }
                Draw::Line { pts, color, width } => draw_line(frame, pts, *color, *width, &st, s),
            }
        }
    }
}

fn draw_sprite(frame: &mut Pixmap, sp: &Sprite, st: &St, s: f32) {
    // degenerate (e.g. `grow` at scaleX(0)); a determinant test, so 90°/270° rotations still draw
    if (st.tf.sx * st.tf.sy - st.tf.kx * st.tf.ky).abs() < 1e-6 {
        return;
    }
    let (w, h) = (sp.pix.width() as f32, sp.pix.height() as f32);
    let (mut l, mut t, mut r, mut b) = (0.0, 0.0, w, h);
    if let Some(c) = st.clip {
        l = (c.x * s - sp.ox as f32).max(0.0);
        t = (c.y * s - sp.oy as f32).max(0.0);
        r = (c.right() * s - sp.ox as f32).min(w);
        b = (c.bottom() * s - sp.oy as f32).min(h);
        if r <= l || b <= t {
            return;
        }
    }
    let (ox, oy) = (sp.ox + st.off.0, sp.oy + st.off.1);
    if st.tf.is_identity() {
        // at rest: integer offset, fast path
        let clip = st.clip.map(|_| (ox + l.round() as i32, oy + t.round() as i32, ox + r.round() as i32, oy + b.round() as i32));
        blend_at(frame, &sp.pix, ox, oy, st.op, clip);
        return;
    }
    let Some(rect) = Rect::from_ltrb(l, t, r, b) else { return };
    let m = st.tf.pre_translate(ox as f32, oy as f32);
    let paint = Paint {
        shader: Pattern::new(sp.pix.as_ref(), SpreadMode::Pad, FilterQuality::Bilinear, st.op.min(1.0), Transform::identity()),
        anti_alias: true,
        ..Default::default()
    };
    frame.fill_rect(rect, &paint, m, None);
}

fn draw_line(frame: &mut Pixmap, pts: &[(f32, f32)], color: Rgba, width: f32, st: &St, s: f32) {
    let total: f32 = pts.windows(2).map(|w| ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt()).sum();
    let mut left = total * st.draw_p;
    let mut out = vec![pts[0]];
    for w in pts.windows(2) {
        let seg = ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt();
        if seg <= left {
            out.push(w[1]);
            left -= seg;
        } else {
            let f = if seg > 0.0 { left / seg } else { 0.0 };
            out.push((w[0].0 + (w[1].0 - w[0].0) * f, w[0].1 + (w[1].1 - w[0].1) * f));
            break;
        }
    }
    let Some(path) = polyline(&out, false) else { return };
    let stroke = Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
    let tf = st.tf.pre_concat(Transform::from_scale(s, s));
    frame.stroke_path(&path, &paint(color.alpha(color.a * st.op.min(1.0))), &stroke, tf, None);
}
