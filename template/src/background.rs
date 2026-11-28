//! The animated stage background: navy radial gradient, drifting 60 px grid (masked toward the
//! edges) and a soft green glow. Seamless 16 s loop, same formulas as engine.html.
use crate::paint::{blend_at, rgba};
use tiny_skia::{GradientStop, Mask, Paint, Pixmap, Point, RadialGradient, Rect, SpreadMode, Transform};

pub const W: f32 = 1920.0;
pub const H: f32 = 1080.0;

pub struct Background {
    s: f32,
    base: Pixmap,
    grid_mask: Mask,
    glow: Pixmap,
}

// #glow: 1100×1100 at right:-300 top:-60, radial-gradient(circle, rgba(61,220,132,.12) 0%, transparent 62%)
const GLOW_CX: f32 = W - 1100.0 + 300.0 + 550.0;
const GLOW_CY: f32 = -60.0 + 550.0;
const GLOW_R: f32 = 550.0 * std::f32::consts::SQRT_2;
const GLOW_REACH: f32 = GLOW_R * 0.62;

/// Cheap deterministic per-pixel noise in [-0.5, 0.5) for dithering.
fn noise(x: u32, y: u32, c: u32) -> f32 {
    let mut h = x.wrapping_mul(0x8da6b343) ^ y.wrapping_mul(0xd8163841) ^ c.wrapping_mul(0xcb1ab31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1e995);
    h ^= h >> 15;
    (h & 0xffff) as f32 / 65536.0 - 0.5
}

impl Background {
    pub fn new(s: f32) -> Background {
        let (w, h) = ((W * s) as u32, (H * s) as u32);
        // #stage: radial-gradient(ellipse 1500px 1050px at 35% 40%, #13213F 0%, #0B1428 48%, #060A14 100%)
        let stops: [(f32, [f32; 3]); 3] =
            [(0.0, [0x13 as f32, 0x21 as f32, 0x3F as f32]), (0.48, [0x0B as f32, 0x14 as f32, 0x28 as f32]), (1.0, [0x06 as f32, 0x0A as f32, 0x14 as f32])];
        let mut base = Pixmap::new(w, h).unwrap();
        let (cx, cy, rx, ry) = (0.35 * W, 0.40 * H, 1500.0, 1050.0);
        // #gridwrap mask: radial-gradient(ellipse at 60% 50%, black 10%, transparent 78%), farthest-corner
        let (mx, my) = (0.6 * W, 0.5 * H);
        let (mrx, mry) = (mx.max(W - mx) * std::f32::consts::SQRT_2, my.max(H - my) * std::f32::consts::SQRT_2);
        let mut mask = vec![0u8; (w * h) as usize];
        {
            let px = base.data_mut();
            for y in 0..h {
                let yc = (y as f32 + 0.5) / s;
                for x in 0..w {
                    let xc = (x as f32 + 0.5) / s;
                    let d = (((xc - cx) / rx).powi(2) + ((yc - cy) / ry).powi(2)).sqrt().min(1.0);
                    let (a, b, f) = if d <= stops[1].0 { (stops[0].1, stops[1].1, d / stops[1].0) } else { (stops[1].1, stops[2].1, (d - stops[1].0) / (1.0 - stops[1].0)) };
                    let i = ((y * w + x) * 4) as usize;
                    for c in 0..3 {
                        let v = a[c] + (b[c] - a[c]) * f + noise(x, y, c as u32);
                        px[i + c] = v.round().clamp(0.0, 255.0) as u8;
                    }
                    px[i + 3] = 255;
                    let md = (((xc - mx) / mrx).powi(2) + ((yc - my) / mry).powi(2)).sqrt();
                    let ma = 1.0 - ((md - 0.10) / (0.78 - 0.10)).clamp(0.0, 1.0);
                    mask[(y * w + x) as usize] = (ma * 255.0 + noise(x, y, 7)).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        let grid_mask = Mask::from_vec(mask, tiny_skia::IntSize::from_wh(w, h).unwrap()).unwrap();
        // The glow is a soft gradient with no edges, so it is pre-rendered once and moved in whole
        // device pixels (indistinguishable from sub-pixel motion, much cheaper).
        let gs = (2.0 * GLOW_REACH * s).ceil() as u32 + 2;
        let mut glow = Pixmap::new(gs, gs).unwrap();
        let c = gs as f32 / 2.0;
        let shader = RadialGradient::new(
            Point::from_xy(c, c),
            0.0,
            Point::from_xy(c, c),
            GLOW_R * s,
            vec![GradientStop::new(0.0, rgba(61, 220, 132, 0.12).sk()), GradientStop::new(0.62, rgba(61, 220, 132, 0.0).sk())],
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap();
        glow.fill_rect(Rect::from_xywh(0.0, 0.0, gs as f32, gs as f32).unwrap(), &Paint { shader, ..Default::default() }, Transform::identity(), None);
        Background { s, base, grid_mask, glow }
    }

    pub fn new_frame(&self) -> Pixmap {
        self.base.clone()
    }

    pub fn draw(&self, frame: &mut Pixmap, t: f32) {
        frame.data_mut().copy_from_slice(self.base.data());
        // #grid: 2160×1320 at (-120, -120), 1px lines every 60px, drifting 7.5 / 3.75 px/s,
        // masked by the radial #gridwrap mask. Drawn directly with exact (anti-aliased) coverage.
        let gx = -120.0 + (t * 7.5) % 60.0;
        let gy = -120.0 + (t * 3.75) % 60.0;
        let (fw, fh) = (frame.width() as i32, frame.height() as i32);
        let s = self.s;
        let mask = self.grid_mask.data();
        let px = frame.data_mut();
        let col = [61u32, 220, 132];
        // coverage of device pixel [p, p+1) by the span [a, b)
        let cover = |p: i32, a: f32, b: f32| ((p as f32 + 1.0).min(b) - (p as f32).max(a)).max(0.0);
        let mut blend = |x: i32, y: i32, cov: f32| {
            let i = (y * fw + x) as usize;
            let a = 0.06 * cov * mask[i] as f32 / 255.0;
            if a <= 0.0 {
                return;
            }
            let p = &mut px[i * 4..i * 4 + 3];
            for c in 0..3 {
                p[c] = (p[c] as f32 + (col[c] as f32 - p[c] as f32) * a + 0.5) as u8;
            }
        };
        let (gy0, gy1) = (((gy * s).floor() as i32).max(0), (((gy + 1320.0) * s).ceil() as i32).min(fh));
        let (gx0, gx1) = (((gx * s).floor() as i32).max(0), (((gx + 2160.0) * s).ceil() as i32).min(fw));
        for k in 0..36 {
            let (a, b) = ((gx + k as f32 * 60.0) * s, (gx + k as f32 * 60.0 + 1.0) * s);
            for x in (a.floor() as i32).max(0)..(b.ceil() as i32).min(fw) {
                let c = cover(x, a, b);
                for y in gy0..gy1 {
                    blend(x, y, c * cover(y, gy * s, (gy + 1320.0) * s).min(1.0));
                }
            }
        }
        for k in 0..22 {
            let (a, b) = ((gy + k as f32 * 60.0) * s, (gy + k as f32 * 60.0 + 1.0) * s);
            for y in (a.floor() as i32).max(0)..(b.ceil() as i32).min(fh) {
                let c = cover(y, a, b);
                for x in gx0..gx1 {
                    blend(x, y, c * cover(x, gx * s, (gx + 2160.0) * s).min(1.0));
                }
            }
        }
        let tau = std::f32::consts::TAU;
        let (dx, dy) = ((tau * t / 16.0).sin() * 40.0, (tau * t / 16.0).cos() * 30.0);
        let half = self.glow.width() as f32 / 2.0;
        let gx = ((GLOW_CX + dx) * self.s - half).round() as i32;
        let gy = ((GLOW_CY + dy) * self.s - half).round() as i32;
        blend_at(frame, &self.glow, gx, gy, 1.0, None);
    }
}
