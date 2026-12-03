// SPDX-License-Identifier: MIT
//! The CodeOps HQ channel intro: search bar -> click -> ring reveal -> logo + tagline, then a
//! seamless 16 s hold. A direct port of the original `intro.html` animation (`render(t)`), drawn
//! the way Chrome drew it, so the native frames match the old Chrome-rendered intro.
//!
//! Timeline (seconds): the build takes 6.2 s; everything after 6.2 s repeats every 16 s (grid 8/16 s,
//! glow 16 s, halo 4 s, caret 1 s), so any length is the build plus the hold looped.
use crate::audio::Audio;
use crate::background::{Background, Base, BgOpts, Geometry, default_stops};
use crate::fonts::{Family, fonts};
use crate::paint::{self, R, Rgba, blur_alpha, hex, rgba};
use crate::text::{self, Flow, Item, Layout, TStyle};
use anyhow::{Context, Result, bail};
use tiny_skia::{FillRule, LineCap, Mask, Path, PathBuilder, Pixmap, PixmapPaint, Rect, Stroke, StrokeDash, Transform};

pub const DEFAULT_QUERY: &str = "CodeOps HQ";
pub const DEFAULT_TAGLINE: &str = "Programming, Linux and DevOps";
/// The build (search -> logo + tagline) lasts 6.2 s; then the hold loops every 16 s.
pub const BUILD: f64 = 6.2;
pub const HOLD: f64 = 16.0;
pub const MIN_LENGTH: f64 = 7.0;

const LOGO_PNG: &[u8] = include_bytes!("../assets/codeops-logo.png");

const GREEN: Rgba = hex(0x3DDC84);
const CYAN: Rgba = hex(0x33E2FC);
const WHITE: Rgba = hex(0xF4F7FB);
const MUTED: Rgba = hex(0x8A97B2);
const COLORS: [Rgba; 4] = [GREEN, CYAN, GREEN, WHITE];

// ---- easing, as in intro.html (f64 like JavaScript numbers) ----
fn clamp(p: f64) -> f64 {
    p.clamp(0.0, 1.0)
}
fn ease_out(p: f64) -> f64 {
    1.0 - (1.0 - clamp(p)).powi(3)
}
fn ease_in(p: f64) -> f64 {
    clamp(p).powi(3)
}
fn ease_in_out(p: f64) -> f64 {
    let p = clamp(p);
    if p < 0.5 { 4.0 * p * p * p } else { 1.0 - (-2.0 * p + 2.0).powi(3) / 2.0 }
}
fn ease_back(p: f64) -> f64 {
    let p = clamp(p);
    let (c1, c3) = (1.7, 2.7);
    1.0 + c3 * (p - 1.0).powi(3) + c1 * (p - 1.0).powi(2)
}
fn seg(t: f64, a: f64, b: f64) -> f64 {
    clamp((t - a) / (b - a))
}
fn lerp(a: f64, b: f64, p: f64) -> f64 {
    a + (b - a) * p
}

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Dot,
    Square,
    Cross,
}

struct Particle {
    shape: Shape,
    color: Rgba,
    burst_a: bool,
    a: f64,
    r0: f64,
    r1: f64,
    t0: f64,
    life: f64,
    s: f64,
    spin: f64,
}

/// The deterministic particles of intro.html (Park-Miller generator, seed 11).
fn particles() -> Vec<Particle> {
    let mut seed: i64 = 11;
    let mut rnd = move || {
        seed = (seed * 16807) % 2147483647;
        seed as f64 / 2147483647.0
    };
    let mut out = vec![];
    let mut mk = |burst_a: bool, shapes: &[Shape], n: usize, t0: f64, r0: f64, r1: f64, life: f64, size: f64| {
        for i in 0..n {
            let shape = shapes[(rnd() * shapes.len() as f64).floor() as usize];
            let color = COLORS[(rnd() * 4.0).floor() as usize];
            let a = (i as f64 / n as f64) * std::f64::consts::PI * 2.0 + (rnd() - 0.5) * 0.5;
            let r0 = r0 * (0.8 + 0.4 * rnd());
            let r1 = r1 * (0.7 + 0.6 * rnd());
            let t0 = t0 + rnd() * 0.06;
            let life = life * (0.8 + 0.4 * rnd());
            let s = size * (0.6 + 0.8 * rnd());
            let spin = (rnd() - 0.5) * 360.0;
            out.push(Particle { shape, color, burst_a, a, r0, r1, t0, life, s, spin });
        }
    };
    use Shape::*;
    mk(true, &[Dot, Dot, Square], 12, 2.70, 46.0, 150.0, 0.75, 1.0);
    mk(false, &[Dot, Dot, Square, Cross], 26, 4.25, 170.0, 560.0, 1.15, 1.2);
    out
}

/// A line of text laid out once: glyph outlines (relative to the line box top-left) and the full
/// width including trailing spaces (the page uses `white-space: pre`).
struct TextLine {
    layout: Layout,
    w: f32,
}

fn text_line(s: &str, style: &TStyle, colored_prefix: Option<(&str, Rgba)>) -> TextLine {
    let mut items = vec![];
    if let Some((p, c)) = colored_prefix {
        items.push(Item::Text(p.to_string(), TStyle { color: c, ..*style }));
    }
    items.push(Item::Text(s.to_string(), *style));
    let flow = Flow { width: None, avail: 1e9, nowrap: true, center: false };
    let layout = text::layout(&items, style, &flow);
    // trailing spaces are not in the layout width; add their advance (+ letter-spacing)
    let full: String = colored_prefix.map(|p| p.0).unwrap_or("").to_string() + s;
    let trailing = full.chars().rev().take_while(|c| *c == ' ').count();
    let f = fonts();
    let font = f.primary(style.family, style.weight);
    let face = &f.list[font].face;
    let adv = face.glyph_index(' ').and_then(|g| face.glyph_hor_advance(g)).unwrap_or(0) as f32 * style.size / f.list[font].upm;
    let sc = text::scale();
    let adv = (adv * sc).floor() / sc;
    let w = if trailing == full.chars().count() { 0.0 } else { layout.w } + trailing as f32 * (adv + style.ls);
    TextLine { layout, w }
}

/// Options for the intro picture.
#[derive(Clone, Debug)]
pub struct Opts {
    pub query: String,
    pub tagline: String,
    /// Replacement logo (PNG); `None` = the built-in CodeOps HQ logo.
    pub logo: Option<std::path::PathBuf>,
    /// Leave out the stage (gradient, grid, glow) and the black fades: alpha video.
    pub transparent: bool,
}

/// A logo prepared for drawing: premultiplied mip levels (level 0 = the full image).
struct Logo {
    mips: Vec<Pixmap>,
    /// the box it is drawn into (CSS px): x, y, w, h
    rect: R,
}

pub struct Intro {
    s: f32,
    bg: Option<Background>,
    halo: Option<Pixmap>,
    logo: Logo,
    parts: Vec<Particle>,
    /// query typed so far, by character count
    query: Vec<TextLine>,
    /// "> " + tagline typed so far, by character count
    tag: Vec<TextLine>,
}

// #halo: 1300x1000 at (310, -30): radial-gradient(ellipse, rgba(51,226,252,.12) 0%, rgba(61,220,132,.06) 35%, transparent 65%)
const HALO: R = R::new(310.0, -30.0, 1300.0, 1000.0);

impl Intro {
    pub fn new(opts: &Opts, scale: u32) -> Result<Intro> {
        let s = scale as f32;
        text::set_scale(s);
        text::set_device_advances(true);
        let bg = (!opts.transparent).then(|| {
            let g = crate::theme::theme().g;
            let o = BgOpts {
                base: Base::Gradient(default_stops()),
                grid: Some((g, 0.07)),
                glow: Some((g, 0.10)),
                // #bg at 50% 45%; #gridwrap mask at 50% 48%, 12% -> 72%; #glowbg 1200 px box at (360, -100)
                geom: Geometry { grad: (0.5, 0.45, 1500.0, 1050.0), mask: (0.5, 0.48, 0.12, 0.72), glow_center: Some((960.0, 500.0)), glow_half: 600.0, glow_stop: 0.60 },
            };
            Background::new(s, 1920.0, 1080.0, &o)
        });
        let logo_png = match &opts.logo {
            Some(p) => std::fs::read(p).with_context(|| format!("reading {}", p.display()))?,
            None => LOGO_PNG.to_vec(),
        };
        let img = Pixmap::decode_png(&logo_png).context("decoding the logo PNG")?;
        // the logo box of intro.html; another logo is fitted inside it, keeping its aspect ratio
        let (bx, by, bw, bh) = (606.9f32, 158.1f32, 692.9f32, 631.1f32);
        let rect = if opts.logo.is_none() {
            R::new(bx, by, bw, bh)
        } else {
            let k = (bw / img.width() as f32).min(bh / img.height() as f32);
            let (w, h) = (img.width() as f32 * k, img.height() as f32 * k);
            R::new(bx + (bw - w) / 2.0, by + (bh - h) / 2.0, w, h)
        };
        let logo = Logo { mips: mipmaps(img), rect };
        let mono = |size: f32, color: Rgba, ls: f32| TStyle { ls, ..TStyle::new(Family::Mono, 700, size, color) };
        let qs = mono(54.0, WHITE, 1.0);
        let query_chars: Vec<char> = opts.query.chars().collect();
        let query = (0..=query_chars.len()).map(|n| text_line(&query_chars[..n].iter().collect::<String>(), &qs, None)).collect();
        let ts = mono(42.0, MUTED, 2.0);
        let tag_chars: Vec<char> = opts.tagline.chars().collect();
        let tag = (0..=tag_chars.len()).map(|n| text_line(&tag_chars[..n].iter().collect::<String>(), &ts, Some(("> ", GREEN)))).collect();
        Ok(Intro { s, bg, halo: Some(halo_layer(s)), logo, parts: particles(), query, tag })
    }

    /// Frame size in device pixels.
    pub fn size(&self) -> (u32, u32) {
        ((1920.0 * self.s) as u32, (1080.0 * self.s) as u32)
    }

    pub fn blank(&self) -> Pixmap {
        let (w, h) = self.size();
        Pixmap::new(w, h).unwrap()
    }

    /// The animation time of output frame `n` (counted from 0 s) at `fps`: the build plays once,
    /// then the hold repeats. At 30 fps this is exactly the timing of the old rendered pieces.
    pub fn time_of(n: u64, fps: u32) -> f64 {
        let build = (BUILD * fps as f64).round() as u64;
        if n < build { n as f64 / fps as f64 } else { BUILD + ((n - build) % (HOLD * fps as f64).round() as u64) as f64 / fps as f64 }
    }

    /// Paint the whole frame at animation time `t`.
    pub fn draw(&self, frame: &mut Pixmap, t: f64) {
        let s = self.s;
        match &self.bg {
            Some(bg) => bg.draw(frame, t as f32),
            None => frame.fill(tiny_skia::Color::TRANSPARENT),
        }
        // #halo
        if let Some(h) = &self.halo {
            let op = ease_out(seg(t, 4.3, 5.2)) * (0.85 + 0.15 * (2.0 * std::f64::consts::PI * t / 4.0).sin());
            if op > 0.0 {
                let (ox, oy) = ((HALO.x * s).floor() as i32 - 1, (HALO.y * s).floor() as i32 - 1);
                paint::blend_at(frame, h, ox, oy, op as f32, None);
            }
        }

        // ---- search icon position (x of lens centre) ----
        let ex = ease_in_out(seg(t, 1.15, 1.75));
        let cm = ease_in_out(seg(t, 3.60, 3.95));
        let x = lerp(lerp(960.0, 1350.0, ex), 960.0, cm);

        self.draw_bar(frame, t, ex, x);
        self.draw_dot(frame, t);
        self.draw_lens(frame, t, x);
        self.draw_disc(frame, t);
        self.draw_particles(frame, t);
        self.draw_logo(frame, t);
        self.draw_tagline(frame, t);

        // #black: fade in from black
        if self.bg.is_some() {
            let o = 1.0 - ease_out(seg(t, 0.0, 0.35));
            fade(frame, o as f32, false);
        }
    }

    fn draw_bar(&self, frame: &mut Pixmap, t: f64, ex: f64, x: f64) {
        let op = if t < 1.15 { 0.0 } else { 1.0 - seg(t, 3.62, 3.80) };
        if op <= 0.0 {
            return;
        }
        let co = ease_in_out(seg(t, 3.25, 3.65));
        let w = lerp(lerp(120.0, 900.0, ex), 120.0, co);
        let right = x + 60.0;
        let s = self.s;
        let (bl, bw) = snap_box(right - w, w);
        let bx = R::new(bl, 480.0, bw, 120.0);
        let Some(mut layer) = Layer::new(bx.inflate(140.0).offset(0.0, 30.0).union(bx.inflate(4.0)), s, frame) else { return };
        let tf = layer.tf(s);
        let shape = paint::rrect(bx, [60.0; 4]).unwrap();
        // box-shadow: 0 30px 80px rgba(0,0,0,.6), 0 0 0 1px rgba(61,220,132,.08) (first on top)
        if let Some(ring) = paint::rrect(bx.inflate(1.0), [61.0; 4]) {
            paint::blurred_fill(&mut layer.pix, &ring, Some(&shape), 0.0, rgba(61, 220, 132, 0.08), tf);
        }
        if let Some(sh) = paint::rrect(bx.offset(0.0, 30.0), [60.0; 4]) {
            paint::blurred_fill(&mut layer.pix, &sh, Some(&shape), 40.0 * s, rgba(0, 0, 0, 0.6), tf);
        }
        layer.pix.fill_path(&shape, &paint::paint(rgba(8, 13, 26, 0.94)), FillRule::Winding, tf, None);
        // #q (clipped to the padding box): the query and the caret
        let qop = 1.0 - seg(t, 3.25, 3.45);
        if qop > 0.0 {
            let pad = R::new(bx.x + 3.0, bx.y + 3.0, bx.w - 6.0, bx.h - 6.0);
            if let Some(mut q) = Layer::new(pad, s, frame) {
                let qtf = q.tf(s);
                let n = (clamp((t - 1.85) / 0.65) * (self.query.len() - 1) as f64).round() as usize;
                let line = &self.query[n];
                let (qx, qy) = (pad.x + 58.0, pad.y);
                // flex item, centered in the 114 px line
                let ty = qy + (114.0 - line.layout.h) / 2.0;
                fill_glyphs(&mut q.pix, line, qx, ty, qtf);
                // visible from 1.7 s, solid while typing, then blinking
                let caret_on = t >= 1.70 && (t < 2.5 || ((t - 2.5) * 3.0).floor() as i64 % 2 == 0);
                if caret_on {
                    let caret = snap_rect(R::new(qx + line.w + 6.0, qy + 28.0, 4.0, 58.0), 1.0);
                    let p = paint::rrect(caret, [0.0; 4]).unwrap();
                    paint::blurred_fill(&mut q.pix, &p, Some(&p), 5.0 * s, GREEN, qtf);
                    q.pix.fill_path(&p, &paint::paint(GREEN), FillRule::Winding, qtf, None);
                }
                // overflow: hidden with border-radius clips to the padding box curve
                let clip = paint::rrect(pad, [57.0; 4]).unwrap();
                q.clip(&clip, qtf);
                q.composite_onto(&mut layer, qop as f32);
            }
        }
        if let Some(ring) = paint::border_ring(bx, [60.0; 4], 3.0) {
            layer.pix.fill_path(&ring, &paint::paint(hex(0x2A3A5E)), FillRule::EvenOdd, tf, None);
        }
        layer.composite(frame, op as f32);
    }

    fn draw_dot(&self, frame: &mut Pixmap, t: f64) {
        let d_in = ease_out(seg(t, 0.15, 0.35));
        let d_out = seg(t, 0.55, 0.70);
        let op = d_in * (1.0 - d_out);
        if op <= 0.0 {
            return;
        }
        let sc = 0.6 + 0.4 * d_in + 0.15 * (t * 18.0).sin() * (1.0 - d_out);
        let s = self.s;
        let (cx, cy) = (960.0f32, 506.0f32);
        let Some(mut layer) = Layer::new(R::new(cx - 70.0, cy - 70.0, 140.0, 140.0), s, frame) else { return };
        let tf = layer.tf(s).pre_concat(scale_about(sc as f32, cx, cy));
        let k = sc as f32 * s;
        let c = paint::circle(cx, cy, 8.0).unwrap();
        // box-shadow: 0 0 14px #3DDC84, 0 0 34px rgba(61,220,132,.7) (first on top)
        paint::blurred_fill(&mut layer.pix, &c, Some(&c), 17.0 * k, rgba(61, 220, 132, 0.7), tf);
        paint::blurred_fill(&mut layer.pix, &c, Some(&c), 7.0 * k, GREEN, tf);
        layer.pix.fill_path(&c, &paint::paint(GREEN), FillRule::Winding, tf, None);
        layer.composite(frame, op as f32);
    }

    fn draw_lens(&self, frame: &mut Pixmap, t: f64, x: f64) {
        let mo = seg(t, 3.95, 4.12);
        let op = if t < 0.55 { 0.0 } else { 1.0 - mo };
        if op <= 0.0 {
            return;
        }
        let press = seg(t, 2.55, 2.66);
        let rel = seg(t, 2.66, 2.95);
        let mut ls = if t < 2.55 {
            1.0
        } else if t < 2.66 {
            1.0 - 0.18 * ease_out(press)
        } else {
            0.82 + 0.18 * ease_back(rel)
        };
        ls *= 1.0 + 0.25 * mo;
        let s = self.s;
        let (left, top) = (snap_box(x - 60.0, 120.0).0, 480.0f32);
        let (cx, cy) = (left + 60.0, top + 60.0);
        let Some(mut layer) = Layer::new(R::new(left - 150.0, top - 150.0, 420.0, 420.0), s, frame) else { return };
        let tf = layer.tf(s).pre_concat(scale_about(ls as f32, cx, cy)).pre_translate(left, top);
        // ring r=27 at (52,52), stroke 9, round caps, dash C*rd from the top (rotate(-90))
        let circ = 2.0 * std::f64::consts::PI * 27.0;
        let rd = ease_in_out(seg(t, 0.55, 0.95));
        let len = (circ * rd) as f32;
        if len > 0.0 {
            // SVG circles start at 3 o'clock and run clockwise; rotate(-90) moves the start to 12
            let ring_tf = tf.pre_concat(Transform::from_rotate_at(-90.0, 52.0, 52.0));
            let st = Stroke { width: 9.0, line_cap: LineCap::Round, dash: StrokeDash::new(vec![len, circ as f32], 0.0), ..Default::default() };
            layer.pix.stroke_path(&circle_from_right(52.0, 52.0, 27.0), &paint::paint(GREEN), &st, ring_tf, None);
        }
        if t >= 0.95 {
            let hd = ease_out(seg(t, 0.95, 1.15)) as f32;
            let mut pb = PathBuilder::new();
            pb.move_to(72.0, 72.0);
            pb.line_to(72.0 + 22.0 * hd, 72.0 + 22.0 * hd + if hd == 0.0 { 0.001 } else { 0.0 });
            if let Some(p) = pb.finish() {
                let st = Stroke { width: 10.0, line_cap: LineCap::Round, ..Default::default() };
                layer.pix.stroke_path(&p, &paint::paint(GREEN), &st, tf, None);
            }
        }
        // filter: drop-shadow(0 0 10px rgba(61,220,132,.8)) drop-shadow(0 0 24px rgba(61,220,132,.45))
        // Chrome uses the drop-shadow length as the standard deviation (not half of it, as for box-shadow)
        let k = ls as f32 * s;
        drop_shadow(&mut layer.pix, 10.0 * k, rgba(61, 220, 132, 0.8));
        drop_shadow(&mut layer.pix, 24.0 * k, rgba(61, 220, 132, 0.45));
        layer.composite(frame, op as f32);
    }

    fn draw_disc(&self, frame: &mut Pixmap, t: f64) {
        if t < 3.98 {
            return;
        }
        let g1 = ease_out(seg(t, 3.98, 4.25));
        let g2 = ease_out(seg(t, 4.25, 4.60));
        let g3 = ease_out(seg(t, 4.60, 5.20));
        let op = 1.0 - g3;
        if op <= 0.0 {
            return;
        }
        let d = lerp(lerp(lerp(70.0, 300.0, g1), 430.0, g2), 640.0, g3);
        let b = lerp(lerp(d / 2.0, 34.0, g2), 3.0, g3);
        let s = self.s;
        let (dl, dw) = snap_box(960.0 - d / 2.0, d);
        let (dt, dh) = snap_box(540.0 - d / 2.0, d);
        let bx = R::new(dl, dt, dw, dh);
        let Some(mut layer) = Layer::new(bx.inflate(70.0), s, frame) else { return };
        let tf = layer.tf(s);
        let (cx, cy, r) = (bx.x + bx.w / 2.0, bx.y + bx.h / 2.0, bx.w / 2.0);
        let outer = paint::circle(cx, cy, r).unwrap();
        // box-shadow: 0 0 40px rgba(61,220,132,.65) (outside the box)
        paint::blurred_fill(&mut layer.pix, &outer, Some(&outer), 20.0 * s, rgba(61, 220, 132, 0.65), tf);
        // (while the disc is filled, b = D/2 before snapping: Chrome leaves a sub-pixel hole too)
        let ri = r - lu(b);
        if ri > 0.0 {
            // inset 0 0 30px rgba(61,220,132,.35): inside the padding box, fading inwards
            let inner = paint::circle(cx, cy, ri).unwrap();
            inset_shadow(&mut layer.pix, &inner, 15.0 * s, rgba(61, 220, 132, 0.35), tf);
            let mut pb = PathBuilder::new();
            pb.push_path(&outer);
            pb.push_path(&inner);
            if let Some(ring) = pb.finish() {
                layer.pix.fill_path(&ring, &paint::paint(GREEN), FillRule::EvenOdd, tf, None);
            }
        } else {
            layer.pix.fill_path(&outer, &paint::paint(GREEN), FillRule::Winding, tf, None);
        }
        layer.composite(frame, op as f32);
    }

    fn draw_particles(&self, frame: &mut Pixmap, t: f64) {
        let s = self.s;
        for p in &self.parts {
            let q = (t - p.t0) / p.life;
            if !(0.0..=1.0).contains(&q) {
                continue;
            }
            let (cx, cy) = (if p.burst_a { 1350.0 } else { 960.0 }, 540.0);
            let r = lerp(p.r0, p.r1, ease_out(q));
            let op = (1.0 - ease_in(q)) * if q < 0.08 { q / 0.08 } else { 1.0 };
            if op <= 0.0 {
                continue;
            }
            let (tx, ty) = ((cx + p.a.cos() * r - 5.0) as f32, (cy + p.a.sin() * r - 5.0) as f32);
            let sc = (p.s * (1.0 - 0.4 * q)) as f32;
            let rot = (p.spin * q) as f32;
            let size = if p.shape == Shape::Cross { 18.0 } else { 10.0 };
            let o = size / 2.0;
            let Some(mut layer) = Layer::new(R::new(tx - 30.0, ty - 30.0, size + 60.0, size + 60.0), s, frame) else { continue };
            // transform: translate() scale() rotate(), origin = the element's center
            let m = layer.tf(s).pre_translate(tx + o, ty + o).pre_scale(sc, sc).pre_concat(Transform::from_rotate(rot)).pre_translate(-o, -o);
            match p.shape {
                Shape::Dot | Shape::Square => {
                    let rad = if p.shape == Shape::Dot { 5.0 } else { 2.0 };
                    let sh = paint::rrect(R::new(0.0, 0.0, 10.0, 10.0), [rad; 4]).unwrap();
                    paint::blurred_fill(&mut layer.pix, &sh, Some(&sh), 5.0 * sc * s, p.color, m);
                    layer.pix.fill_path(&sh, &paint::paint(p.color), FillRule::Winding, m, None);
                }
                Shape::Cross => {
                    for deg in [45.0f32, -45.0] {
                        let bar = paint::rrect(R::new(7.0, 0.0, 4.0, 18.0), [2.0; 4]).unwrap();
                        let bm = m.pre_concat(Transform::from_rotate_at(deg, 9.0, 9.0));
                        layer.pix.fill_path(&bar, &paint::paint(p.color), FillRule::Winding, bm, None);
                    }
                }
            }
            layer.composite(frame, op as f32);
        }
    }

    fn draw_logo(&self, frame: &mut Pixmap, t: f64) {
        if t < 4.25 {
            return;
        }
        let lo = ease_out(seg(t, 4.25, 4.55));
        let lg = ease_in_out(seg(t, 4.45, 5.35));
        let lsc = (lerp(0.30, 0.52, lo) + (1.0 - 0.52) * lg) as f32;
        let ly = lerp(75.0, 0.0, lg) as f32;
        if lo <= 0.0 {
            return;
        }
        let s = self.s;
        // the image box is pixel-snapped (device px) before the transform
        let r = snap_rect(self.logo.rect, s);
        // transform-origin 353.1px 306.9px of the 692.9 x 631.1 box
        let (ox, oy) = (606.9 + 353.1, 158.1 + 306.9);
        let m = Transform::from_scale(s, s).pre_translate(0.0, ly).pre_concat(scale_about(lsc, ox, oy));
        // device size of the drawn image -> mip level (largest level still >= the drawn size)
        let img = &self.logo.mips[0];
        let k = r.w * lsc * s / img.width() as f32;
        let mut level = 0;
        while level + 1 < self.logo.mips.len() && k <= 0.5f32.powi(level as i32 + 1) {
            level += 1;
        }
        let mip = &self.logo.mips[level];
        let (sx, sy) = (r.w / mip.width() as f32, r.h / mip.height() as f32);
        let img_tf = m.pre_translate(r.x, r.y).pre_scale(sx, sy);
        let pp = PixmapPaint { opacity: lo as f32, quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() };
        frame.draw_pixmap(0, 0, mip.as_ref(), &pp, img_tf, None);
    }

    fn draw_tagline(&self, frame: &mut Pixmap, t: f64) {
        if t < 5.3 {
            return;
        }
        let s = self.s;
        let n = (clamp((t - 5.35) / 0.85) * (self.tag.len() - 1) as f64).round() as usize;
        let line = &self.tag[n];
        // centered line: text + 6 px margin + 22 px caret
        let lw = line.w + 6.0 + 22.0;
        let x0 = (1920.0 - lw) / 2.0;
        let top = 755.0;
        fill_glyphs(frame, line, x0, top, Transform::from_scale(s, s));
        let blink = if t < 6.2 { true } else { ((t - 6.2) * 2.0).floor() as i64 % 2 == 0 };
        if blink {
            let base = top + line.layout.glyphs.first().map_or(0.0, |g| g.y.round());
            // the inline-block is pixel-snapped in CSS px (the glyphs keep device precision)
            let caret = snap_rect(R::new(x0 + line.w + 6.0, base + 8.0 - 44.0, 22.0, 44.0), 1.0);
            if let Some(r) = Rect::from_xywh(caret.x * s, caret.y * s, caret.w * s, caret.h * s) {
                frame.fill_rect(r, &paint::paint(GREEN), Transform::identity(), None);
            }
        }
    }

    /// Fade the finished frame to black (or to transparent, for alpha video) by `o` (0..1).
    pub fn fade_out(&self, frame: &mut Pixmap, o: f32) {
        fade(frame, o, self.bg.is_none());
    }
}

/// Multiply a frame by (1 - o): a black layer of opacity `o` on top (`alpha` = also fade alpha).
fn fade(frame: &mut Pixmap, o: f32, alpha: bool) {
    let a = (o.clamp(0.0, 1.0) * 255.0).round() as u32;
    if a == 0 {
        return;
    }
    let inv = 255 - a;
    for p in frame.data_mut().as_chunks_mut::<4>().0 {
        for c in &mut p[..3] {
            *c = div255(*c as u32 * inv) as u8;
        }
        if alpha {
            p[3] = div255(p[3] as u32 * inv) as u8;
        } else if p[3] != 255 {
            p[3] = (a + div255(p[3] as u32 * inv)) as u8;
        }
    }
}

#[inline(always)]
fn div255(x: u32) -> u32 {
    (x + 128 + ((x + 128) >> 8)) >> 8
}

/// A circle path starting at 3 o'clock and running clockwise (screen coordinates), like SVG's.
fn circle_from_right(cx: f32, cy: f32, r: f32) -> Path {
    const K: f32 = 0.552_284_8;
    let mut pb = PathBuilder::new();
    pb.move_to(cx + r, cy);
    pb.cubic_to(cx + r, cy + r * K, cx + r * K, cy + r, cx, cy + r);
    pb.cubic_to(cx - r * K, cy + r, cx - r, cy + r * K, cx - r, cy);
    pb.cubic_to(cx - r, cy - r * K, cx - r * K, cy - r, cx, cy - r);
    pb.cubic_to(cx + r * K, cy - r, cx + r, cy - r * K, cx + r, cy);
    pb.close();
    pb.finish().unwrap()
}

fn scale_about(k: f32, cx: f32, cy: f32) -> Transform {
    Transform::from_row(k, 0.0, 0.0, k, cx * (1.0 - k), cy * (1.0 - k))
}

/// A CSS length as a Chrome LayoutUnit (1/64 px, rounded down).
fn lu(v: f64) -> f32 {
    ((v * 64.0).floor() / 64.0) as f32
}

/// Chrome's pixel snapping of a box (layout in CSS px LayoutUnits): the left edge and the right
/// edge (left + width) are each rounded to whole CSS px. Returns (left, width).
fn snap_box(left: f64, width: f64) -> (f32, f32) {
    let (l, w) = (lu(left), lu(width));
    let x0 = (l + 0.0).round();
    (x0, (l + w).round() - x0)
}

/// Snap a CSS-px rect to whole device pixels (Chrome's pixel-snapped box painting).
fn snap_rect(r: R, s: f32) -> R {
    let (x0, y0) = ((r.x * s).round(), (r.y * s).round());
    let (x1, y1) = (((r.x + r.w) * s).round(), ((r.y + r.h) * s).round());
    R::new(x0 / s, y0 / s, (x1 - x0) / s, (y1 - y0) / s)
}

fn fill_glyphs(pix: &mut Pixmap, line: &TextLine, x: f32, y: f32, tf: Transform) {
    for (p, c) in text::glyph_paths(&line.layout, x, y, 0) {
        pix.fill_path(&p, &paint::paint(c), FillRule::Winding, tf, None);
    }
}

/// Composite a drop-shadow of the layer's alpha under its contents (CSS `filter: drop-shadow`).
fn drop_shadow(pix: &mut Pixmap, sigma: f32, color: Rgba) {
    let (w, h) = (pix.width() as usize, pix.height() as usize);
    let mut a: Vec<u8> = pix.data().as_chunks::<4>().0.iter().map(|p| p[3]).collect();
    blur_alpha(&mut a, w, h, sigma);
    let ca = color.a;
    let rgb = [color.r as f32, color.g as f32, color.b as f32];
    for (p, &m) in pix.data_mut().as_chunks_mut::<4>().0.iter_mut().zip(&a) {
        if m == 0 {
            continue;
        }
        let sa = (m as f32 * ca).round() as u32; // shadow alpha (8-bit)
        let inv = 255 - p[3] as u32;
        for c in 0..3 {
            let sc = (rgb[c] * sa as f32 / 255.0).round() as u32;
            p[c] = (p[c] as u32 + div255(sc * inv)).min(255) as u8;
        }
        p[3] = (p[3] as u32 + div255(sa * inv)).min(255) as u8;
    }
}

/// CSS inset box-shadow (no offset, no spread) inside `inner`: the padding box filled with
/// `color` except where the blurred padding-box shape covers it.
fn inset_shadow(pix: &mut Pixmap, inner: &Path, sigma: f32, color: Rgba, tf: Transform) {
    let (w, h) = (pix.width(), pix.height());
    let (Some(mut hole), Some(mut clip)) = (Mask::new(w, h), Mask::new(w, h)) else { return };
    hole.fill_path(inner, FillRule::Winding, true, tf);
    clip.fill_path(inner, FillRule::Winding, true, tf);
    blur_alpha(hole.data_mut(), w as usize, h as usize, sigma);
    for (m, c) in hole.data_mut().iter_mut().zip(clip.data()) {
        *m = (((255 - *m as u32) * *c as u32 + 127) / 255) as u8;
    }
    if let Some(full) = Rect::from_xywh(0.0, 0.0, w as f32, h as f32) {
        pix.fill_rect(full, &paint::paint(color), Transform::identity(), Some(&hole));
    }
}

/// Premultiplied mip chain built like Skia's SkMipmap: each level halves the previous one (sizes
/// rounded down) with a box filter: 2 taps per axis for an even source size, 1-2-1 for an odd one;
/// sums are shifted right (truncated), as Skia does.
fn mipmaps(img: Pixmap) -> Vec<Pixmap> {
    let mut out = vec![img];
    loop {
        let prev = out.last().unwrap();
        let (pw, ph) = (prev.width() as usize, prev.height() as usize);
        let (w, h) = (pw / 2, ph / 2);
        if w < 1 || h < 1 || out.len() > 6 {
            break;
        }
        let mut next = Pixmap::new(w as u32, h as u32).unwrap();
        let src = prev.data();
        let dst = next.data_mut();
        // taps and weights along one axis: even -> [1, 1] / 2, odd -> [1, 2, 1] / 4
        let taps = |odd: bool| -> &'static [u32] { if odd { &[1, 2, 1] } else { &[1, 1] } };
        let (tx, ty) = (taps(pw % 2 == 1), taps(ph % 2 == 1));
        let shift = (tx.iter().sum::<u32>() * ty.iter().sum::<u32>()).trailing_zeros();
        for y in 0..h {
            for x in 0..w {
                for c in 0..4 {
                    let mut v = 0u32;
                    for (j, wy) in ty.iter().enumerate() {
                        for (i, wx) in tx.iter().enumerate() {
                            let (xx, yy) = ((2 * x + i).min(pw - 1), (2 * y + j).min(ph - 1));
                            v += wx * wy * src[(yy * pw + xx) * 4 + c] as u32;
                        }
                    }
                    dst[(y * w + x) * 4 + c] = (v >> shift) as u8;
                }
            }
        }
        out.push(next);
    }
    out
}

/// The halo gradient at full opacity (premultiplied 8-bit, dithered like Chrome's gradients),
/// with a 1-pixel transparent border; drawn at (HALO.x * s - 1, HALO.y * s - 1).
fn halo_layer(s: f32) -> Pixmap {
    let (w, h) = ((HALO.w * s).ceil() as u32 + 2, (HALO.h * s).ceil() as u32 + 2);
    let mut pix = Pixmap::new(w, h).unwrap();
    // ellipse, farthest-corner: radii = half-size x sqrt(2)
    let (rx, ry) = (HALO.w / 2.0 * std::f32::consts::SQRT_2, HALO.h / 2.0 * std::f32::consts::SQRT_2);
    let (cx, cy) = (HALO.w / 2.0, HALO.h / 2.0);
    // premultiplied stops: (position, [r, g, b] * a, a)
    let stops = [(0.0f32, [51.0 * 0.12, 226.0 * 0.12, 252.0 * 0.12], 0.12f32), (0.35, [61.0 * 0.06, 220.0 * 0.06, 132.0 * 0.06], 0.06), (0.65, [0.0; 3], 0.0)];
    let px = pix.data_mut();
    for y in 1..h - 1 {
        let yc = ((y - 1) as f32 + 0.5) / s;
        for x in 1..w - 1 {
            let xc = ((x - 1) as f32 + 0.5) / s;
            let d = (((xc - cx) / rx).powi(2) + ((yc - cy) / ry).powi(2)).sqrt();
            if d >= 0.65 {
                continue;
            }
            let (k, f) = if d < 0.35 { (0, d / 0.35) } else { (1, (d - 0.35) / 0.30) };
            let (a0, a1) = (stops[k], stops[k + 1]);
            let a = a0.2 + (a1.2 - a0.2) * f;
            let a8 = (a * 255.0 + 0.5).floor();
            let dith = dither(x as i32 - 1, y as i32 - 1);
            let i = ((y * w + x) * 4) as usize;
            for c in 0..3 {
                px[i + c] = (a0.1[c] + (a1.1[c] - a0.1[c]) * f + dith + 0.5).floor().clamp(0.0, a8) as u8;
            }
            px[i + 3] = a8 as u8;
        }
    }
    pix
}

/// Skia's 8x8 ordered dither, in 8-bit levels (same as the stage background's).
fn dither(x: i32, y: i32) -> f32 {
    let (x, y) = (x as u32, (y ^ x) as u32);
    let m = (y & 1) << 5 | (x & 1) << 4 | (y & 2) << 2 | (x & 2) << 1 | (y & 4) >> 1 | (x & 4) >> 2;
    m as f32 * (2.0 / 128.0) - 63.0 / 128.0
}

/// A transparent layer covering part of the frame (device pixels), composited with opacity.
struct Layer {
    pix: Pixmap,
    ox: i32,
    oy: i32,
}

impl Layer {
    /// A layer over `b` (CSS px), clipped to the frame.
    fn new(b: R, s: f32, frame: &Pixmap) -> Option<Layer> {
        let x0 = ((b.x * s).floor() as i32 - 2).max(0);
        let y0 = ((b.y * s).floor() as i32 - 2).max(0);
        let x1 = ((b.right() * s).ceil() as i32 + 2).min(frame.width() as i32);
        let y1 = ((b.bottom() * s).ceil() as i32 + 2).min(frame.height() as i32);
        if x1 <= x0 || y1 <= y0 {
            return None;
        }
        Some(Layer { pix: Pixmap::new((x1 - x0) as u32, (y1 - y0) as u32)?, ox: x0, oy: y0 })
    }

    /// CSS px -> this layer's pixels.
    fn tf(&self, s: f32) -> Transform {
        Transform::from_row(s, 0.0, 0.0, s, -self.ox as f32, -self.oy as f32)
    }

    /// Keep only what is inside `clip` (anti-aliased).
    fn clip(&mut self, clip: &Path, tf: Transform) {
        let Some(mut m) = Mask::new(self.pix.width(), self.pix.height()) else { return };
        m.fill_path(clip, FillRule::Winding, true, tf);
        for (p, &c) in self.pix.data_mut().as_chunks_mut::<4>().0.iter_mut().zip(m.data()) {
            if c == 255 {
                continue;
            }
            for v in p.iter_mut() {
                *v = div255(*v as u32 * c as u32) as u8;
            }
        }
    }

    fn composite(&self, frame: &mut Pixmap, opacity: f32) {
        paint::blend_at(frame, &self.pix, self.ox, self.oy, opacity, None);
    }

    fn composite_onto(&self, other: &mut Layer, opacity: f32) {
        paint::blend_at(&mut other.pix, &self.pix, self.ox - other.ox, self.oy - other.oy, opacity, None);
    }
}

// ---------------------------------------------------------------- sound

/// The six intro sounds: name, then the embedded FLAC pieces and their timing (`sound.conf`).
pub const SOUNDS: [&str; 6] = ["original", "bright", "soft", "cinematic", "electronic", "lofi"];
pub const DEFAULT_SOUND: &str = "cinematic";

struct SoundPieces {
    intro: &'static [u8],
    bed: &'static [u8],
    exit: &'static [u8],
    conf: &'static str,
}

macro_rules! sound {
    ($n:literal) => {
        SoundPieces {
            intro: include_bytes!(concat!("../assets/intro/", $n, "/intro_A.flac")),
            bed: include_bytes!(concat!("../assets/intro/", $n, "/bed_loop_16s.flac")),
            exit: include_bytes!(concat!("../assets/intro/", $n, "/exit.flac")),
            conf: include_str!(concat!("../assets/intro/", $n, "/sound.conf")),
        }
    };
}

fn pieces(name: &str) -> Option<SoundPieces> {
    Some(match name {
        "original" => sound!("original"),
        "bright" => sound!("bright"),
        "soft" => sound!("soft"),
        "cinematic" => sound!("cinematic"),
        "electronic" => sound!("electronic"),
        "lofi" => sound!("lofi"),
        _ => return None,
    })
}

/// `KEY=value` lines of a sound.conf.
fn conf_value(conf: &str, key: &str) -> Result<f64> {
    conf.lines()
        .filter_map(|l| l.split_once('='))
        .find(|(k, _)| k.trim() == key)
        .and_then(|(_, v)| v.trim().trim_matches('"').parse().ok())
        .with_context(|| format!("sound.conf has no {key}"))
}

/// The intro sound at `length` seconds, mixed the way make-intro.sh does with ffmpeg: the
/// one-shot part, then the 16 s bed looped, trimmed to the length; with an ending, the bed fades
/// out (quarter-sine) over the last FADE seconds and the exit sound ends exactly at the end.
pub fn sound(name: &str, length: f64, ending: bool) -> Result<Audio> {
    let p = pieces(name).with_context(|| format!("unknown sound {name:?}; use one of: {}", SOUNDS.join(", ")))?;
    let intro = Audio::from_flac(p.intro)?;
    let bed = Audio::from_flac(p.bed)?;
    let exit = Audio::from_flac(p.exit)?;
    if intro.rate != 48000 || bed.rate != 48000 || exit.rate != 48000 || intro.channels != 2 || bed.channels != 2 || exit.channels != 2 {
        bail!("sound {name}: pieces must be 48 kHz stereo");
    }
    let ch = 2usize;
    let total = (length * 48000.0).round() as usize;
    let mut out: Vec<i32> = Vec::with_capacity(total * ch);
    out.extend_from_slice(&intro.samples[..intro.samples.len().min(total * ch)]);
    while out.len() < total * ch {
        let need = total * ch - out.len();
        out.extend_from_slice(&bed.samples[..bed.samples.len().min(need)]);
    }
    if ending {
        let fade = conf_value(p.conf, "FADE")?;
        let exit_len = conf_value(p.conf, "EXIT_LEN")?;
        // afade=t=out:st=LEN-FADE:d=FADE:curve=qsin
        let st = ((length - fade) * 48000.0).round().max(0.0) as usize;
        let fl = (fade * 48000.0).round().max(1.0);
        for i in st..total {
            let x = ((i - st) as f64 / fl).min(1.0);
            let g = ((1.0 - x) * std::f64::consts::FRAC_PI_2).sin();
            for c in 0..ch {
                let v = &mut out[i * ch + c];
                *v = (*v as f64 * g).round() as i32;
            }
        }
        // adelay=(LEN-EXIT_LEN) s, amix normalize=0 (a plain sum), clipped to 24 bits
        let at = ((length - exit_len) * 1000.0 + 0.5).floor() as usize * 48;
        for (j, &v) in exit.samples.iter().enumerate() {
            let k = at * ch + j;
            if k >= out.len() {
                break;
            }
            out[k] = (out[k] + v).clamp(-(1 << 23), (1 << 23) - 1);
        }
    }
    Ok(Audio { rate: 48000, channels: 2, samples: out })
}

#[cfg(test)]
mod tests {
    /// Every embedded sound decodes, and the particles match intro.html's first values.
    #[test]
    fn sounds_and_particles() {
        for name in super::SOUNDS {
            let a = super::sound(name, 12.5, true).unwrap();
            assert_eq!(a.frames(), 600_000, "{name}");
        }
        let p = super::particles();
        assert_eq!(p.len(), 38);
    }
}

// ---------------------------------------------------------------- command

pub const LONG_ABOUT: &str = "\
Make the CodeOps HQ channel intro at any length, with one of six built-in sounds.

The build (search bar -> click -> ring reveal -> logo + tagline) takes 6.2 s; then the logo holds
for as long as you need (a seamless 16 s loop), so an intro voiceover fits, and the video fades to
black at the end. Every run also writes a -silent copy; when it already exists it is reused, so
switching the sound takes seconds (--force renders it again).

Everything is built in (animation, logo, fonts, sounds). With ffmpeg installed the sound is AAC
in an .mp4; with a built-in encoder it is 24-bit PCM in a .mov.";

pub const HELP: &str = "\
SOUNDS (--sound):
  original     the sound of the old intro, re-timed to this animation
  bright       UI blips, sparkle, A-major pad
  soft         subtle, noise-based, low hit
  cinematic    trailer hits, reverse crash into a \"braaam\" (default)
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
  motion intro 12.5 --query \"Your Channel\" --tagline \"Your tagline\" --logo logo.png
  motion intro --at 5 still.png                  one PNG at t = 5 s

The typing sounds are timed to the default query (10 characters) and tagline (29 characters).";

#[derive(clap::Args, Debug)]
pub struct IntroArgs {
    /// Length in seconds (at least 7).
    #[arg(default_value = "12.5", value_name = "SECONDS")]
    pub length: String,
    /// Output file [default: CodeOpsHQ-Intro-<length>s-<4K|1080p>-<sound>.mp4].
    pub output: Option<std::path::PathBuf>,
    /// Sound: original, bright, soft, cinematic, electronic, lofi, all or none.
    #[arg(long, default_value = DEFAULT_SOUND, value_name = "NAME", add = crate::complete::sounds())]
    pub sound: String,
    /// No fade at the end (to cut the intro yourself).
    #[arg(long)]
    pub no_ending: bool,
    /// Write only the sound(s), as 24-bit WAV files.
    #[arg(long)]
    pub audio_only: bool,
    /// Text typed into the search bar.
    #[arg(long, default_value = DEFAULT_QUERY, value_name = "TEXT")]
    pub query: String,
    /// Tagline typed under the logo.
    #[arg(long, default_value = DEFAULT_TAGLINE, value_name = "TEXT")]
    pub tagline: String,
    /// Another logo (PNG with transparency), fitted into the logo area.
    #[arg(long, value_name = "FILE.png", add = crate::complete::png_files())]
    pub logo: Option<std::path::PathBuf>,
    /// Write one PNG of the moment at SECONDS instead of a video.
    #[arg(long, value_name = "SECONDS")]
    pub at: Option<f64>,
    /// Start at SECONDS into the intro (to render a part of it; no minimum length then).
    #[arg(long, value_name = "SECONDS", default_value_t = 0.0)]
    pub start: f64,
    #[command(flatten)]
    pub size: crate::cli::Size,
    #[command(flatten)]
    pub enc: crate::cli::Encode,
}

/// `path` with its extension replaced (keeps dots in the name, unlike `with_extension` on "12.5s").
fn with_ext(base: &str, suffix: &str, ext: &str) -> std::path::PathBuf {
    if ext.is_empty() { format!("{base}{suffix}").into() } else { format!("{base}{suffix}.{ext}").into() }
}

pub fn run(mut a: IntroArgs) -> Result<()> {
    use crate::output::{self, Codec, Format};
    let t_all = std::time::Instant::now();
    // `motion intro out.mp4`: a single argument that is not a number is the output
    if a.output.is_none() && a.length.parse::<f64>().is_err() {
        a.output = Some(std::mem::replace(&mut a.length, "12.5".into()).into());
    }
    let len: f64 = a.length.parse().ok().filter(|v: &f64| v.is_finite() && *v > 0.0).with_context(|| format!("length {:?} is not a number of seconds", a.length))?;
    let ending = !a.no_ending;
    // the ending needs the whole build plus a moment of hold (parts without an ending can be shorter)
    if ending && a.start == 0.0 && len < MIN_LENGTH && a.at.is_none() {
        bail!("the intro must be at least {MIN_LENGTH} seconds long (or use --no-ending)");
    }
    let sounds: Vec<&str> = match a.sound.as_str() {
        "all" => SOUNDS.to_vec(),
        "none" => vec![],
        s if SOUNDS.contains(&s) => vec![s],
        s => bail!("unknown sound {s:?}; use one of: {} all none", SOUNDS.join(" ")),
    };
    let scale = a.size.get(2);
    let res = match scale {
        1 => "1080p".to_string(),
        2 => "4K".to_string(),
        k => format!("{}p", 1080 * k),
    };
    let tag = if ending { format!("{}s-{res}", a.length) } else { format!("{}s-NoEnding-{res}", a.length) };
    let out_given = a.output.as_ref().map(|p| p.to_string_lossy().into_owned());

    if a.audio_only {
        for s in &sounds {
            let o = match &out_given {
                Some(o) if sounds.len() == 1 => o.clone(),
                _ if ending => format!("CodeOpsHQ-Intro-Sound-{s}-{}s.wav", a.length),
                _ => format!("CodeOpsHQ-Intro-Sound-{s}-{}s-NoEnding.wav", a.length),
            };
            sound(s, len, ending)?.write_wav(o.as_ref(), 24)?;
            println!("wrote {o}");
        }
        return Ok(());
    }
    if a.query.chars().count() != DEFAULT_QUERY.len() || a.tagline.chars().count() != DEFAULT_TAGLINE.len() {
        eprintln!("note: the typing sounds are timed to {} query and {} tagline characters", DEFAULT_QUERY.len(), DEFAULT_TAGLINE.len());
    }
    let opts = Opts { query: a.query.clone(), tagline: a.tagline.clone(), logo: a.logo.clone(), transparent: a.enc.transparent };
    crate::fonts::init()?;
    let intro = Intro::new(&opts, scale)?;
    let fps = a.enc.fps.unwrap_or(30);

    if let Some(at) = a.at {
        let o = out_given.unwrap_or_else(|| format!("CodeOpsHQ-Intro-at-{at}s.png"));
        let mut fr = intro.blank();
        intro.draw(&mut fr, Intro::time_of((at * fps as f64).round() as u64, fps));
        output::save_png(&fr, o.as_ref())?;
        println!("wrote {o}");
        return Ok(());
    }

    let (format, codec) = crate::cli::resolve(&a.enc)?;
    let builtin = codec != Codec::Ffmpeg;
    let ext = format.ext();
    // a file with sound from a built-in encoder is a QuickTime .mov (H.264 + PCM)
    let sound_ext = if builtin && format == Format::Mp4 { "mov" } else { ext };
    let base = match &out_given {
        Some(o) => {
            let p = std::path::Path::new(o);
            match p.extension() {
                Some(e) if !p.is_dir() && ["mp4", "mov", "webm"].contains(&e.to_string_lossy().as_ref()) => o[..o.len() - e.len() - 1].to_string(),
                _ => o.clone(),
            }
        }
        None => format!("CodeOpsHQ-Intro-{tag}"),
    };
    let silent = if sounds.is_empty() && out_given.is_some() { with_ext(&base, "", ext) } else { with_ext(&base, "-silent", ext) };
    let frames = (len * fps as f64).round() as u64;
    let start = (a.start * fps as f64).round() as u64;
    if silent.exists() && !a.enc.force {
        println!("reusing {} (use --force to render it again)", silent.display());
    } else {
        let t0 = std::time::Instant::now();
        let spec = output::Spec { frames: frames as u32, fps, size: intro.size(), scale, format, codec, audio: None, crf: a.enc.crf };
        let fade_from = len - 0.5;
        output::render_video(&spec, &silent, &intro.blank(), |_| Ok(()), |fr, i, ()| {
            intro.draw(fr, Intro::time_of(start + i as u64, fps));
            let t = i as f64 / fps as f64;
            if ending && t >= fade_from {
                intro.fade_out(fr, ((t - fade_from) / 0.5) as f32);
            }
            Ok(())
        })?;
        println!("wrote {} ({frames} frames in {:.1} s)", silent.display(), t0.elapsed().as_secs_f32());
    }
    for s in &sounds {
        let o = match &out_given {
            Some(_) if sounds.len() == 1 => with_ext(&base, "", sound_ext),
            _ => with_ext(&base, &format!("-{s}"), sound_ext),
        };
        let audio = sound(s, len, ending)?;
        if format == Format::Png {
            let w = with_ext(&base, &format!("-{s}"), "wav");
            audio.write_wav(&w, 24)?;
            println!("wrote {}", w.display());
            continue;
        }
        if builtin {
            crate::mp4mux::remux_with_audio(&silent, &audio, &o)?;
        } else {
            mux_ffmpeg(&silent, &audio, format, &o)?;
        }
        println!("wrote {}", o.display());
    }
    if builtin && !sounds.is_empty() && format == Format::Mp4 {
        println!("note: built-in encoders store the sound as 24-bit PCM, so files with sound are .mov");
    }
    println!("done in {:.1} s", t_all.elapsed().as_secs_f32());
    Ok(())
}

/// Add `audio` to the video `src` with ffmpeg (video copied): AAC 320k in mp4, PCM in mov, Opus in webm.
fn mux_ffmpeg(src: &std::path::Path, audio: &Audio, format: crate::output::Format, out: &std::path::Path) -> Result<()> {
    use crate::output::Format;
    let wav = out.with_extension("part.wav");
    audio.write_wav(&wav, 24)?;
    let tmp = out.with_extension(format!("part.{}", format.ext()));
    let mut cmd = std::process::Command::new("ffmpeg");
    cmd.args(["-hide_banner", "-loglevel", "error", "-y", "-i"]).arg(src).arg("-i").arg(&wav).args(["-map", "0:v", "-map", "1:a", "-c:v", "copy"]);
    match format {
        Format::Mp4 => cmd.args(["-c:a", "aac", "-b:a", "320k", "-movflags", "+faststart"]),
        Format::Mov => cmd.args(["-c:a", "pcm_s24le"]),
        _ => cmd.args(["-c:a", "libopus", "-b:a", "320k"]),
    };
    let status = cmd.arg(&tmp).status().context("starting ffmpeg");
    let _ = std::fs::remove_file(&wav);
    if !status?.success() {
        let _ = std::fs::remove_file(&tmp);
        bail!("ffmpeg failed adding the sound to {}", out.display());
    }
    std::fs::rename(&tmp, out)?;
    Ok(())
}
