// SPDX-License-Identifier: MIT
//! Brand palette (see BRAND.md) and canvas size, set per scene file at run time.
//! The defaults are the CodeOps HQ colors and 1920x1080.
use crate::paint::{Rgba, hex};
use std::sync::RwLock;

/// The palette scene files can refer to by name (and that the helpers use for their defaults).
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    /// Green: recommended / success / highlights
    pub g: Rgba,
    /// Orange: avoid / root / warnings
    pub o: Rgba,
    /// Text
    pub w: Rgba,
    /// Muted text
    pub gr: Rgba,
    /// Blue: neutral
    pub b: Rgba,
    /// Lines / borders
    pub line: Rgba,
    /// Darkest background (code boxes, edges)
    pub bg: Rgba,
}

pub const DEFAULT: Theme = Theme {
    g: hex(0x3DDC84),
    o: hex(0xFF8A3D),
    w: hex(0xF4F7FB),
    gr: hex(0x8A97B2),
    b: hex(0x5AA9FF),
    line: hex(0x2A3A5E),
    bg: hex(0x060A14),
};

impl Default for Theme {
    fn default() -> Theme {
        DEFAULT
    }
}

/// Built-in names: canonical name first, then aliases.
pub const NAMES: &[&[&str]] = &[&["g", "green"], &["o", "orange"], &["w", "white"], &["gr", "gray", "grey"], &["b", "blue"], &["line"], &["bg"]];

impl Theme {
    pub fn by_canonical(&self, name: &str) -> Option<Rgba> {
        Some(match name {
            "g" => self.g,
            "o" => self.o,
            "w" => self.w,
            "gr" => self.gr,
            "b" => self.b,
            "line" => self.line,
            "bg" => self.bg,
            _ => return None,
        })
    }
    pub fn set_canonical(&mut self, name: &str, c: Rgba) {
        match name {
            "g" => self.g = c,
            "o" => self.o = c,
            "w" => self.w = c,
            "gr" => self.gr = c,
            "b" => self.b = c,
            "line" => self.line = c,
            "bg" => self.bg = c,
            _ => {}
        }
    }
    /// Canonical name for a built-in name or alias.
    pub fn canonical(name: &str) -> Option<&'static str> {
        NAMES.iter().find(|g| g.contains(&name)).map(|g| g[0])
    }
    /// Names (and long aliases) for every palette color.
    pub fn named(&self) -> Vec<(String, Rgba)> {
        let mut v = vec![];
        for group in NAMES {
            let c = self.by_canonical(group[0]).unwrap();
            for n in *group {
                v.push((n.to_string(), c));
            }
        }
        v.push(("black".into(), hex(0x000000)));
        v
    }
}

static THEME: RwLock<Theme> = RwLock::new(DEFAULT);
static EXTRA: RwLock<Vec<(String, Rgba)>> = RwLock::new(Vec::new());
static CANVAS: RwLock<(f32, f32)> = RwLock::new((1920.0, 1080.0));

/// The active palette.
pub fn theme() -> Theme {
    *THEME.read().unwrap()
}

pub fn set_theme(t: Theme) {
    *THEME.write().unwrap() = t;
}

/// Canvas size in CSS px.
pub fn canvas() -> (f32, f32) {
    *CANVAS.read().unwrap()
}

pub fn set_canvas(w: f32, h: f32) {
    *CANVAS.write().unwrap() = (w, h);
}

/// Custom palette names from the scene file (usable as `<span class="name">` in text too).
pub fn extra(name: &str) -> Option<Rgba> {
    EXTRA.read().unwrap().iter().find(|(n, _)| n == name).map(|(_, c)| *c)
}

pub fn set_extra(v: Vec<(String, Rgba)>) {
    *EXTRA.write().unwrap() = v;
}
