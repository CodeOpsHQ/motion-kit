// SPDX-License-Identifier: MIT
//! Colors, rounded-rect paths and blur: the low-level drawing pieces.
use tiny_skia::{Color, FillRule, Mask, Paint, Path, PathBuilder, Pixmap, Rect, Shader, Transform};

/// An sRGB color with float alpha (like CSS `rgba()`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: f32,
}

/// `#RRGGBB`
pub const fn hex(v: u32) -> Rgba {
    Rgba { r: (v >> 16) as u8, g: (v >> 8) as u8, b: v as u8, a: 1.0 }
}

/// `rgba(r, g, b, a)`
pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Rgba {
    Rgba { r, g, b, a }
}

pub const TRANSPARENT: Rgba = rgba(0, 0, 0, 0.0);

impl Rgba {
    /// Same color with a different alpha (e.g. `${color}55` in the JS version).
    pub const fn alpha(self, a: f32) -> Rgba {
        Rgba { a, ..self }
    }
    /// Between two colors: `p` of the other one.
    pub fn mix(self, other: Rgba, p: f32) -> Rgba {
        let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * p).round() as u8;
        Rgba { r: m(self.r, other.r), g: m(self.g, other.g), b: m(self.b, other.b), a: self.a }
    }
    pub fn sk(self) -> Color {
        Color::from_rgba(self.r as f32 / 255.0, self.g as f32 / 255.0, self.b as f32 / 255.0, self.a.clamp(0.0, 1.0))
            .unwrap_or(Color::TRANSPARENT)
    }
    pub fn visible(self) -> bool {
        self.a > 0.0
    }
}

pub fn paint(c: Rgba) -> Paint<'static> {
    Paint { shader: Shader::SolidColor(c.sk()), anti_alias: true, ..Default::default() }
}

/// A rectangle in CSS pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct R {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl R {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> R {
        R { x, y, w, h }
    }
    pub fn inflate(self, d: f32) -> R {
        R { x: self.x - d, y: self.y - d, w: self.w + 2.0 * d, h: self.h + 2.0 * d }
    }
    pub fn offset(self, dx: f32, dy: f32) -> R {
        R { x: self.x + dx, y: self.y + dy, ..self }
    }
    pub fn right(self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(self) -> f32 {
        self.y + self.h
    }
    pub fn union(self, o: R) -> R {
        let x = self.x.min(o.x);
        let y = self.y.min(o.y);
        R { x, y, w: self.right().max(o.right()) - x, h: self.bottom().max(o.bottom()) - y }
    }
    /// The part that is also in `o` (empty when they don't touch).
    pub fn cut(self, o: R) -> R {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        R { x, y, w: (self.right().min(o.right()) - x).max(0.0), h: (self.bottom().min(o.bottom()) - y).max(0.0) }
    }
    pub fn from_sk(r: Rect) -> R {
        R { x: r.left(), y: r.top(), w: r.width(), h: r.height() }
    }
}

/// Rounded rectangle path with per-corner radii [top-left, top-right, bottom-right, bottom-left],
/// scaled down the way CSS does when radii don't fit.
pub fn rrect(r: R, radii: [f32; 4]) -> Option<Path> {
    if r.w <= 0.0 || r.h <= 0.0 {
        return None;
    }
    let [mut tl, mut tr, mut br, mut bl] = radii.map(|v| v.max(0.0));
    let mut f: f32 = 1.0;
    for (len, a, b) in [(r.w, tl, tr), (r.w, bl, br), (r.h, tl, bl), (r.h, tr, br)] {
        if a + b > 0.0 {
            f = f.min(len / (a + b));
        }
    }
    if f < 1.0 {
        tl *= f;
        tr *= f;
        br *= f;
        bl *= f;
    }
    if tl + tr + br + bl == 0.0 {
        return Some(PathBuilder::from_rect(Rect::from_xywh(r.x, r.y, r.w, r.h)?));
    }
    const K: f32 = 0.552_284_8;
    let (x0, y0, x1, y1) = (r.x, r.y, r.right(), r.bottom());
    let mut pb = PathBuilder::new();
    pb.move_to(x0 + tl, y0);
    pb.line_to(x1 - tr, y0);
    if tr > 0.0 {
        pb.cubic_to(x1 - tr + tr * K, y0, x1, y0 + tr - tr * K, x1, y0 + tr);
    }
    pb.line_to(x1, y1 - br);
    if br > 0.0 {
        pb.cubic_to(x1, y1 - br + br * K, x1 - br + br * K, y1, x1 - br, y1);
    }
    pb.line_to(x0 + bl, y1);
    if bl > 0.0 {
        pb.cubic_to(x0 + bl - bl * K, y1, x0, y1 - bl + bl * K, x0, y1 - bl);
    }
    pb.line_to(x0, y0 + tl);
    if tl > 0.0 {
        pb.cubic_to(x0, y0 + tl - tl * K, x0 + tl - tl * K, y0, x0 + tl, y0);
    }
    pb.close();
    pb.finish()
}

/// Ring between a rounded rect and the same rect inset by `w` (a CSS border).
pub fn border_ring(r: R, radii: [f32; 4], w: f32) -> Option<Path> {
    let outer = rrect(r, radii)?;
    let inner_r = R::new(r.x + w, r.y + w, r.w - 2.0 * w, r.h - 2.0 * w);
    let mut pb = PathBuilder::new();
    pb.push_path(&outer);
    if let Some(inner) = rrect(inner_r, radii.map(|v| (v - w).max(0.0))) {
        pb.push_path(&inner);
    }
    pb.finish()
}

pub fn circle(cx: f32, cy: f32, r: f32) -> Option<Path> {
    PathBuilder::from_circle(cx, cy, r)
}

/// Polyline path through points.
pub fn polyline(pts: &[(f32, f32)], close: bool) -> Option<Path> {
    let mut pb = PathBuilder::new();
    for (i, &(x, y)) in pts.iter().enumerate() {
        if i == 0 {
            pb.move_to(x, y)
        } else {
            pb.line_to(x, y)
        }
    }
    if close {
        pb.close();
    }
    pb.finish()
}

/// Gaussian blur of an 8-bit alpha buffer, approximated by three box blurs.
pub fn blur_alpha(data: &mut [u8], w: usize, h: usize, sigma: f32) {
    if sigma < 0.3 || w == 0 || h == 0 {
        return;
    }
    let n = 3.0f32;
    let w_ideal = (12.0 * sigma * sigma / n + 1.0).sqrt();
    let mut wl = w_ideal.floor() as i32;
    if wl % 2 == 0 {
        wl -= 1;
    }
    let wu = wl + 2;
    let m = ((12.0 * sigma * sigma - n * (wl * wl) as f32 - 4.0 * n * wl as f32 - 3.0 * n) / (-4.0 * wl as f32 - 4.0)).round() as i32;
    let mut tmp = vec![0u8; data.len()];
    for i in 0..3 {
        let size = if i < m { wl } else { wu };
        let r = ((size - 1) / 2).max(0) as usize;
        box_h(data, &mut tmp, w, h, r);
        box_v(&tmp, data, w, h, r);
    }
}

fn box_h(src: &[u8], dst: &mut [u8], w: usize, h: usize, r: usize) {
    let div = (2 * r + 1) as u32;
    for y in 0..h {
        let row = &src[y * w..(y + 1) * w];
        let out = &mut dst[y * w..(y + 1) * w];
        let mut sum: u32 = row.iter().take(r + 1).map(|&v| v as u32).sum();
        for x in 0..w {
            out[x] = ((sum + div / 2) / div) as u8;
            let add = x + r + 1;
            if add < w {
                sum += row[add] as u32;
            }
            if x >= r {
                sum -= row[x - r] as u32;
            }
        }
    }
}

fn box_v(src: &[u8], dst: &mut [u8], w: usize, h: usize, r: usize) {
    let div = (2 * r + 1) as u32;
    let mut sums = vec![0u32; w];
    for y in 0..=r.min(h - 1) {
        for x in 0..w {
            sums[x] += src[y * w + x] as u32;
        }
    }
    for y in 0..h {
        for x in 0..w {
            dst[y * w + x] = ((sums[x] + div / 2) / div) as u8;
        }
        let add = y + r + 1;
        if add < h {
            for x in 0..w {
                sums[x] += src[add * w + x] as u32;
            }
        }
        if y >= r {
            let sub = y - r;
            for x in 0..w {
                sums[x] -= src[sub * w + x] as u32;
            }
        }
    }
}

/// Fill `shape` into a mask, blur it, optionally cut out `cutout`, then paint `color` through it.
pub fn blurred_fill(pix: &mut Pixmap, shape: &Path, cutout: Option<&Path>, sigma: f32, color: Rgba, tf: Transform) {
    let (w, h) = (pix.width(), pix.height());
    let Some(mut mask) = Mask::new(w, h) else { return };
    mask.fill_path(shape, FillRule::Winding, true, tf);
    blur_alpha(mask.data_mut(), w as usize, h as usize, sigma);
    if let Some(cut) = cutout
        && let Some(mut cm) = Mask::new(w, h)
    {
        cm.fill_path(cut, FillRule::Winding, true, tf);
        for (m, c) in mask.data_mut().iter_mut().zip(cm.data()) {
            *m = ((*m as u32 * (255 - *c as u32) + 127) / 255) as u8;
        }
    }
    if let Some(full) = Rect::from_xywh(0.0, 0.0, w as f32, h as f32) {
        pix.fill_rect(full, &paint(color), Transform::identity(), Some(&mask));
    }
}

#[inline(always)]
fn div255(x: u32) -> u32 {
    (x + 128 + ((x + 128) >> 8)) >> 8
}

/// Fast premultiplied source-over of `src` onto `dst` at integer offset (ox, oy) with `opacity`,
/// limited to the device-pixel clip [cl, cr) × [ct, cb). Used for sprites at rest (no transform).
#[allow(clippy::too_many_arguments)]
pub fn blend_at(dst: &mut Pixmap, src: &Pixmap, ox: i32, oy: i32, opacity: f32, clip: Option<(i32, i32, i32, i32)>) {
    let (dw, dh) = (dst.width() as i32, dst.height() as i32);
    let (sw, sh) = (src.width() as i32, src.height() as i32);
    let (mut x0, mut y0, mut x1, mut y1) = (ox.max(0), oy.max(0), (ox + sw).min(dw), (oy + sh).min(dh));
    if let Some((cl, ct, cr, cb)) = clip {
        x0 = x0.max(cl);
        y0 = y0.max(ct);
        x1 = x1.min(cr);
        y1 = y1.min(cb);
    }
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let op = (opacity.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
    if op == 0 {
        return;
    }
    let sd = src.data();
    let dd = dst.data_mut();
    let n = (x1 - x0) as usize * 4;
    for y in y0..y1 {
        let si = (((y - oy) * sw + (x0 - ox)) * 4) as usize;
        let di = ((y * dw + x0) * 4) as usize;
        let s = &sd[si..si + n];
        let d = &mut dd[di..di + n];
        if op == 255 {
            for (dp, sp) in d.as_chunks_mut::<4>().0.iter_mut().zip(s.as_chunks::<4>().0) {
                let sa = sp[3] as u32;
                if sa == 0 {
                    continue;
                }
                if sa == 255 {
                    *dp = *sp;
                    continue;
                }
                let inv = 255 - sa;
                for c in 0..4 {
                    dp[c] = (sp[c] as u32 + div255(dp[c] as u32 * inv)) as u8;
                }
            }
        } else {
            for (dp, sp) in d.as_chunks_mut::<4>().0.iter_mut().zip(s.as_chunks::<4>().0) {
                if sp[3] == 0 {
                    continue;
                }
                let sa = div255(sp[3] as u32 * op);
                let inv = 255 - sa;
                for c in 0..4 {
                    dp[c] = (div255(sp[c] as u32 * op) + div255(dp[c] as u32 * inv)).min(255) as u8;
                }
            }
        }
    }
}
