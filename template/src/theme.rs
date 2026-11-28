//! CodeOps HQ brand colors (see BRAND.md).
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
