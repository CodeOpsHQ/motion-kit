// SPDX-License-Identifier: MIT
//! The animated stage background: navy radial gradient, drifting 60 px grid (masked toward the
//! edges) and a soft green glow. Seamless 16 s loop, same formulas as engine.html.
//!
//! The pixel arithmetic reproduces Chrome's, fitted against a lossless Chrome screenshot (the
//! original backgrounds/codeops-bg-still-4k.png, now rendered by motion itself; the Chrome file is
//! in git history): Skia's 8x8 ordered dither on gradients, 8-bit
//! premultiplied layers, and the grid layer composited with truncation.
use crate::paint::Rgba;
use tiny_skia::{Mask, Pixmap};

/// The stage's base fill.
#[derive(Clone, Debug)]
pub enum Base {
    /// Radial gradient (ellipse 1500x1050 px at 35% 40%) through these stops (position, rgb).
    Gradient(Vec<(f32, [f32; 3])>),
    Solid([f32; 3]),
    /// Transparent (for overlays).
    None,
}

/// Background options (defaults: the CodeOps navy gradient, green grid and glow).
#[derive(Clone, Debug)]
pub struct BgOpts {
    pub base: Base,
    /// Grid line color and opacity.
    pub grid: Option<(Rgba, f32)>,
    /// Glow color and opacity at its center.
    pub glow: Option<(Rgba, f32)>,
    /// Where the gradient, grid mask and glow sit (the scene stage by default).
    pub geom: Geometry,
}

/// Placement of the background's parts, in CSS px of the canvas.
#[derive(Clone, Copy, Debug)]
pub struct Geometry {
    /// Base gradient ellipse: center as a fraction of the canvas, radii in px.
    pub grad: (f32, f32, f32, f32),
    /// Grid mask `radial-gradient(ellipse at X Y, black A, transparent B)` (farthest-corner):
    /// center as a fraction of the canvas, inner and outer stop.
    pub mask: (f32, f32, f32, f32),
    /// Glow box center; `None` = 250 px left of the right edge, 490 px down (the stage's
    /// `right: -300px; top: -60px` box).
    pub glow_center: Option<(f32, f32)>,
    /// Half the glow box size (`circle` gradient, farthest-corner) and its transparent stop.
    pub glow_half: f32,
    pub glow_stop: f32,
}

impl Default for Geometry {
    fn default() -> Geometry {
        Geometry { grad: (0.35, 0.40, 1500.0, 1050.0), mask: (0.6, 0.5, 0.10, 0.78), glow_center: None, glow_half: 550.0, glow_stop: 0.62 }
    }
}

impl Default for BgOpts {
    fn default() -> BgOpts {
        let g = crate::theme::theme().g;
        BgOpts { base: Base::Gradient(default_stops()), grid: Some((g, 0.06)), glow: Some((g, 0.12)), geom: Geometry::default() }
    }
}

/// #stage: radial-gradient(ellipse 1500px 1050px at 35% 40%, #13213F 0%, #0B1428 48%, #060A14 100%)
pub fn default_stops() -> Vec<(f32, [f32; 3])> {
    vec![(0.0, [0x13 as f32, 0x21 as f32, 0x3F as f32]), (0.48, [0x0B as f32, 0x14 as f32, 0x28 as f32]), (1.0, [0x06 as f32, 0x0A as f32, 0x14 as f32])]
}

pub struct Background {
    s: f32,
    /// canvas width in CSS px
    cw: f32,
    base: Pixmap,
    grid_mask: Mask,
    grid: Option<([f32; 4], f32)>,
    glow: Option<Pixmap>,
    geom: Geometry,
    /// how far the glow gradient reaches (radius x stop)
    glow_reach: f32,
}

// stage #glow: 1100×1100 at right:-300 top:-60, radial-gradient(circle, rgba(61,220,132,.12) 0%, transparent 62%)

/// Skia's ordered dither (SkRasterPipeline `dither` stage): an 8x8 Bayer value in (-0.5, 0.5),
/// in 8-bit levels, added to the color channels of gradients before rounding.
fn skia_dither(x: i32, y: i32) -> f32 {
    let (x, y) = (x as u32, (y ^ x) as u32);
    let m = (y & 1) << 5 | (x & 1) << 4 | (y & 2) << 2 | (x & 2) << 1 | (y & 4) >> 1 | (x & 4) >> 2;
    m as f32 * (2.0 / 128.0) - 63.0 / 128.0
}

/// Round half up, the way Skia converts to 8 bits.
fn q(v: f32) -> f32 {
    (v + 0.5).floor()
}

/// Coverage of device pixel [p, p+1) by the span [a, b).
fn cover(p: i32, a: f32, b: f32) -> f32 {
    ((p as f32 + 1.0).min(b) - (p as f32).max(a)).max(0.0)
}

impl Background {
    /// `cw` x `ch` CSS px canvas at scale `s`.
    pub fn new(s: f32, cw: f32, ch: f32, opts: &BgOpts) -> Background {

        let (w, h) = ((cw * s) as u32, (ch * s) as u32);
        let mut base = Pixmap::new(w, h).unwrap();
        let g = opts.geom;
        let glow_r = g.glow_half * std::f32::consts::SQRT_2;
        let glow_reach = glow_r * g.glow_stop;
        let (cx, cy, rx, ry) = (g.grad.0 * cw, g.grad.1 * ch, g.grad.2, g.grad.3);
        // #gridwrap mask: radial-gradient(ellipse at 60% 50%, black 10%, transparent 78%), farthest-corner
        let (mx, my) = (g.mask.0 * cw, g.mask.1 * ch);
        let (m0, m1) = (g.mask.2, g.mask.3);
        let (mrx, mry) = (mx.max(cw - mx) * std::f32::consts::SQRT_2, my.max(ch - my) * std::f32::consts::SQRT_2);
        let mut mask = vec![0u8; (w * h) as usize];
        {
            let px = base.data_mut();
            for y in 0..h {
                let yc = (y as f32 + 0.5) / s;
                for x in 0..w {
                    let xc = (x as f32 + 0.5) / s;
                    let i = ((y * w + x) * 4) as usize;
                    match &opts.base {
                        Base::Gradient(stops) => {
                            let d = (((xc - cx) / rx).powi(2) + ((yc - cy) / ry).powi(2)).sqrt().min(1.0);
                            let k = stops.iter().position(|st| st.0 >= d).unwrap_or(stops.len() - 1).max(1).min(stops.len() - 1);
                            let ((p0, a), (p1, b)) = (stops[k - 1], stops[k]);
                            let f = if p1 > p0 { ((d - p0) / (p1 - p0)).clamp(0.0, 1.0) } else { 1.0 };
                            let dither = skia_dither(x as i32, y as i32);
                            for c in 0..3 {
                                px[i + c] = q(a[c] + (b[c] - a[c]) * f + dither).clamp(0.0, 255.0) as u8;
                            }
                            px[i + 3] = 255;
                        }
                        Base::Solid(col) => {
                            for c in 0..3 {
                                px[i + c] = q(col[c]).clamp(0.0, 255.0) as u8;
                            }
                            px[i + 3] = 255;
                        }
                        Base::None => {}
                    }
                    // the mask is black -> transparent: only alpha varies, and alpha is not dithered
                    let md = (((xc - mx) / mrx).powi(2) + ((yc - my) / mry).powi(2)).sqrt();
                    let ma = 1.0 - ((md - m0) / (m1 - m0)).clamp(0.0, 1.0);
                    mask[(y * w + x) as usize] = q(ma * 255.0) as u8;
                }
            }
        }
        let grid_mask = Mask::from_vec(mask, tiny_skia::IntSize::from_wh(w, h).unwrap()).unwrap();
        // The glow layer, pre-rendered once as Chrome rasterizes it (dithered gradient, 8-bit
        // premultiplied); each frame it is composited at its sub-pixel position (bilinear).
        let glow = opts.glow.map(|(col, opacity)| {
            let gs = (2.0 * glow_reach * s).ceil() as u32 + 4; // + transparent 1-texel border
            let mut glow = Pixmap::new(gs, gs).unwrap();
            let c = gs as f32 / 2.0;
            // dither phase relative to the glow box's top-left, like Chrome's layer
            let off = (g.glow_half * s - c).round() as i32;
            let rgb = [col.r as f32, col.g as f32, col.b as f32];
            let px = glow.data_mut();
            for y in 1..gs - 1 {
                for x in 1..gs - 1 {
                    let r = ((x as f32 + 0.5 - c).hypot(y as f32 + 0.5 - c)) / (glow_r * s);
                    let a = opacity * col.a * (1.0 - r / g.glow_stop).max(0.0);
                    if a <= 0.0 {
                        continue;
                    }
                    let d = skia_dither(x as i32 + off, y as i32 + off);
                    let a8 = q(a * 255.0);
                    let i = ((y * gs + x) * 4) as usize;
                    for ch in 0..3 {
                        px[i + ch] = q(a * rgb[ch] + d).clamp(0.0, a8) as u8;
                    }
                    px[i + 3] = a8 as u8;
                }
            }
            glow
        });
        let grid = opts.grid.map(|(col, opacity)| {
            let a = opacity * col.a;
            ([q(a * col.r as f32), q(a * col.g as f32), q(a * col.b as f32), q(a * 255.0)], a)
        });
        Background { s, cw, base, grid_mask, grid, glow, geom: g, glow_reach }
    }

    pub fn new_frame(&self) -> Pixmap {
        self.base.clone()
    }

    pub fn draw(&self, frame: &mut Pixmap, t: f32) {
        frame.data_mut().copy_from_slice(self.base.data());
        // #grid: 1px lines every 60px at rgba(61,220,132,.06), drifting 7.5 / 3.75 px/s, masked by
        // the radial #gridwrap mask. It covers the whole frame at every t. Per pixel, like Chrome:
        // 8-bit premultiplied line color scaled by coverage (rounded), horizontal lines (first
        // background image) over vertical ones, times the 8-bit mask (rounded), then source-over
        // onto the stage with truncation.
        let s = self.s;
        let gx = -120.0 + (t * 7.5) % 60.0;
        let gy = -120.0 + (t * 3.75) % 60.0;
        let (fw, fh) = (frame.width() as i32, frame.height() as i32);
        let line_cov = |p: i32, g: f32| {
            let k = ((p as f32 / s - g) / 60.0).floor();
            (-1..=1).map(|o| {
                let a = (g + 60.0 * (k + o as f32)) * s;
                cover(p, a, a + s)
            }).fold(0.0f32, f32::max)
        };
        let cov_v: Vec<f32> = (0..fw).map(|x| line_cov(x, gx)).collect();
        let cov_h: Vec<f32> = (0..fh).map(|y| line_cov(y, gy)).collect();
        if let Some((tex, _)) = self.grid {
            self.draw_grid(frame, &cov_v, &cov_h, tex);
        }
        if let Some(glow) = &self.glow {
            let tau = std::f32::consts::TAU;
            let (dx, dy) = ((tau * t / 16.0).sin() * 40.0, (tau * t / 16.0).cos() * 30.0);
            let half = glow.width() as f32 / 2.0;
            // glow box: 1100x1100 at right:-300, top:-60 -> center (W - 250, 490)
            let (gcx, gcy) = self.geom.glow_center.unwrap_or((self.cw - 250.0, 490.0));
            let (ox, oy) = ((gcx + dx) * self.s - half, (gcy + dy) * self.s - half);
            self.draw_glow_bilinear(frame, glow, ox, oy);
        }
    }

    fn draw_grid(&self, frame: &mut Pixmap, cov_v: &[f32], cov_h: &[f32], tex: [f32; 4]) {
        let (fw, fh) = (frame.width() as i32, frame.height() as i32);
        let mask = self.grid_mask.data();
        let px = frame.data_mut();
        let mut blend = |x: i32, y: i32, cv: f32, ch: f32| {
            let i = (y * fw + x) as usize;
            let m = mask[i] as f32;
            if m == 0.0 {
                return;
            }
            let (ah, av) = (q(ch * tex[3]), q(cv * tex[3]));
            let a = ah + av * (255.0 - ah) / 255.0;
            let a = q(a * m / 255.0);
            let p = &mut px[i * 4..i * 4 + 4];
            for c in 0..3 {
                let col = q(ch * tex[c]) + q(cv * tex[c]) * (255.0 - ah) / 255.0;
                let col = q(col * m / 255.0);
                p[c] = (col + p[c] as f32 * (255.0 - a) / 255.0).floor().min(255.0) as u8;
            }
            p[3] = (a + p[3] as f32 * (255.0 - a) / 255.0).floor().min(255.0) as u8;
        };
        for x in 0..fw {
            let cv = cov_v[x as usize];
            if cv > 0.0 {
                for y in 0..fh {
                    blend(x, y, cv, cov_h[y as usize]);
                }
            }
        }
        for y in 0..fh {
            let ch = cov_h[y as usize];
            if ch > 0.0 {
                for x in 0..fw {
                    if cov_v[x as usize] == 0.0 {
                        blend(x, y, 0.0, ch);
                    }
                }
            }
        }
    }

    /// Composite the glow layer at a fractional offset with bilinear filtering, like Chrome's
    /// compositor moving a layer: premultiplied texels interpolated and rounded, then source-over.
    /// The glow pixmap has a 1-texel transparent border, so neighbours never need bounds checks.
    fn draw_glow_bilinear(&self, frame: &mut Pixmap, glow: &Pixmap, ox: f32, oy: f32) {
        let (ix, iy) = (ox.floor() as i32, oy.floor() as i32);
        let (fx, fy) = (ox - ix as f32, oy - iy as f32);
        let wx = (fx * 256.0).round() as u32;
        let wy = (fy * 256.0).round() as u32;
        let (w0, w1, w2, w3) = ((256 - wx) * (256 - wy), wx * (256 - wy), (256 - wx) * wy, wx * wy);
        let gs = glow.width() as i32;
        let stride = (gs * 4) as usize;
        let src = glow.data();
        let (fw, fh) = (frame.width() as i32, frame.height() as i32);
        let dst = frame.data_mut();
        let c = gs as f32 / 2.0;
        let reach = self.glow_reach * self.s + 2.0;
        // output pixel (x, y) blends texels (tx, ty), (tx-1, ty), (tx, ty-1), (tx-1, ty-1) with
        // tx = x - ix, ty = y - iy; texel row/col 0 and gs-1 are the transparent border
        for y in (iy + 1).max(0)..(iy + gs).min(fh) {
            let ty = y - iy;
            let dy = ty as f32 - c;
            if dy.abs() > reach {
                continue;
            }
            let half_w = (reach * reach - dy * dy).max(0.0).sqrt();
            let x0 = ((ix as f32 + c - half_w).floor() as i32).max(ix + 1).max(0);
            let x1 = ((ix as f32 + c + half_w).ceil() as i32).min(ix + gs).min(fw);
            let (ra, rb) = (&src[ty as usize * stride..], &src[(ty - 1) as usize * stride..]);
            for x in x0..x1 {
                let t = ((x - ix) * 4) as usize;
                let px = |o: usize| (ra[t + o] as u32 * w0 + ra[t - 4 + o] as u32 * w1 + rb[t + o] as u32 * w2 + rb[t - 4 + o] as u32 * w3 + 32768) >> 16;
                let a = px(3);
                if a == 0 {
                    continue;
                }
                let i = ((y * fw + x) * 4) as usize;
                let inv = 255 - a;
                for ch in 0..4 {
                    dst[i + ch] = (px(ch) + (dst[i + ch] as u32 * inv + 127) / 255).min(255) as u8;
                }
            }
        }
    }
}
