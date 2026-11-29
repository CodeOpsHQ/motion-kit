//! CodeOps HQ brand colors (see BRAND.md).
use crate::paint::{Rgba, hex};

pub mod c {
    use crate::paint::{Rgba, hex};
    /// Green: recommended / success / highlights
    pub const G: Rgba = hex(0x3DDC84);
    /// Orange: avoid / root / warnings
    pub const O: Rgba = hex(0xFF8A3D);
    /// Text
    pub const W: Rgba = hex(0xF4F7FB);
    /// Muted text
    pub const GR: Rgba = hex(0x8A97B2);
    /// Blue: neutral
    pub const B: Rgba = hex(0x5AA9FF);
    /// Lines / borders
    pub const LINE: Rgba = hex(0x2A3A5E);
    /// Darkest background (code boxes, edges)
    pub const BG: Rgba = hex(0x060A14);
}

/// The palette scene files can refer to by name.
#[derive(Clone, Debug)]
pub struct Theme {
    pub g: Rgba,
    pub o: Rgba,
    pub w: Rgba,
    pub gr: Rgba,
    pub b: Rgba,
    pub line: Rgba,
    pub bg: Rgba,
}

impl Default for Theme {
    fn default() -> Theme {
        Theme { g: c::G, o: c::O, w: c::W, gr: c::GR, b: c::B, line: c::LINE, bg: c::BG }
    }
}

impl Theme {
    /// Names (and long aliases) for every palette color.
    pub fn named(&self) -> Vec<(String, Rgba)> {
        let mut v = vec![];
        for (names, c) in [
            (&["g", "green"][..], self.g),
            (&["o", "orange"], self.o),
            (&["w", "white"], self.w),
            (&["gr", "gray", "grey"], self.gr),
            (&["b", "blue"], self.b),
            (&["line"], self.line),
            (&["bg"], self.bg),
            (&["black"], hex(0x000000)),
        ] {
            for n in names {
                v.push((n.to_string(), c));
            }
        }
        v
    }
}
