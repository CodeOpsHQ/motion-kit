//! Font loading, weight matching, fallback, shaping and glyph outlines.
//!
//! Inter and JetBrains Mono are embedded in the binary (from ./fonts). Characters they lack
//! (arrows, the ▌ cursor, …) fall back to a system font, the way a browser would.
use anyhow::{Context, Result};
use rustybuzz::ttf_parser::{GlyphId, OutlineBuilder, Tag};
use rustybuzz::{Face, Feature, GlyphBuffer, UnicodeBuffer};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use tiny_skia::PathBuilder;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    Inter,
    Mono,
}

pub struct Font {
    pub face: Face<'static>,
    pub upm: f32,
    pub asc: f32,
    pub desc: f32,
    pub gap: f32,
}

/// A family: available (weight, font index) pairs.
type Fam = Vec<(u16, usize)>;

pub struct Fonts {
    pub list: Vec<Font>,
    inter: Fam,
    mono: Fam,
    fb_sans: Vec<Fam>,
    fb_mono: Vec<Fam>,
    warned: Mutex<HashSet<char>>,
}

static FONTS: OnceLock<Fonts> = OnceLock::new();

pub fn fonts() -> &'static Fonts {
    FONTS.get().expect("fonts::init() not called")
}

pub fn init() -> Result<()> {
    if FONTS.get().is_none() {
        let f = Fonts::load()?;
        let _ = FONTS.set(f);
    }
    Ok(())
}

const EMBEDDED: &[(&str, Family, u16, &[u8])] = &[
    ("Inter 600", Family::Inter, 600, include_bytes!("../fonts/inter-latin-600-normal.woff2")),
    ("Inter 700", Family::Inter, 700, include_bytes!("../fonts/inter-latin-700-normal.woff2")),
    ("Inter 800", Family::Inter, 800, include_bytes!("../fonts/inter-latin-800-normal.woff2")),
    ("Inter 900", Family::Inter, 900, include_bytes!("../fonts/inter-latin-900-normal.woff2")),
    // engine.html maps JBM weight 400 to the 700 file as well
    ("JBM 700", Family::Mono, 400, include_bytes!("../fonts/jetbrains-mono-latin-700-normal.woff2")),
    ("JBM 700", Family::Mono, 700, include_bytes!("../fonts/jetbrains-mono-latin-700-normal.woff2")),
    ("JBM 800", Family::Mono, 800, include_bytes!("../fonts/jetbrains-mono-latin-800-normal.woff2")),
];

/// System fallback fonts, in order of preference (file names searched under the usual font dirs).
const FALLBACK_SANS: &[&str] = &["NotoSans[wght].ttf", "NotoSans-Bold.ttf", "DejaVuSans-Bold.ttf", "LiberationSans-Bold.ttf", "AdwaitaSans-Regular.ttf"];
const FALLBACK_MONO: &[&str] = &[
    "NotoSansMono[wght].ttf",
    "NotoSansMono-Bold.ttf",
    "DejaVuSansMono-Bold.ttf",
    "AdwaitaMono-Bold.ttf",
    "LiberationMono-Bold.ttf",
    "SourceCodePro-Bold.otf",
];

fn make_font(data: &'static [u8], wght: Option<f32>) -> Option<Font> {
    let mut face = Face::from_slice(data, 0)?;
    if let Some(w) = wght {
        face.set_variation(Tag::from_bytes(b"wght"), w);
    }
    let upm = face.units_per_em() as f32;
    let (asc, desc, gap) = (face.ascender() as f32, -(face.descender() as f32), face.line_gap() as f32);
    Some(Font { face, upm, asc, desc, gap })
}

fn find_system_font(name: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    fn walk(dir: &Path, name: &str, depth: u32) -> Option<PathBuf> {
        let rd = std::fs::read_dir(dir).ok()?;
        let mut subdirs = vec![];
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                subdirs.push(p);
            } else if p.file_name().and_then(|n| n.to_str()) == Some(name) {
                return Some(p);
            }
        }
        if depth < 4 {
            for d in subdirs {
                if let Some(p) = walk(&d, name, depth + 1) {
                    return Some(p);
                }
            }
        }
        None
    }
    dirs.iter().find_map(|d| walk(d, name, 0))
}

impl Fonts {
    fn load() -> Result<Fonts> {
        let mut list = vec![];
        let (mut inter, mut mono) = (vec![], vec![]);
        for (name, fam, w, bytes) in EMBEDDED {
            let ttf = woff2_patched::decode::convert_woff2_to_ttf(&mut &bytes[..])
                .map_err(|e| anyhow::anyhow!("decoding {name}: {e:?}"))?;
            let data: &'static [u8] = Box::leak(ttf.into_boxed_slice());
            let f = make_font(data, None).with_context(|| format!("parsing {name}"))?;
            list.push(f);
            match fam {
                Family::Inter => inter.push((*w, list.len() - 1)),
                Family::Mono => mono.push((*w, list.len() - 1)),
            }
        }
        let mut dirs = vec![PathBuf::from("/usr/share/fonts"), PathBuf::from("/usr/local/share/fonts")];
        if let Some(home) = std::env::var_os("HOME") {
            dirs.push(PathBuf::from(&home).join(".local/share/fonts"));
            dirs.push(PathBuf::from(&home).join(".fonts"));
        }
        let load_fb = |names: &[&str], list: &mut Vec<Font>| -> Vec<Fam> {
            let mut fams = vec![];
            for n in names {
                let Some(path) = find_system_font(n, &dirs) else { continue };
                let Ok(bytes) = std::fs::read(&path) else { continue };
                let data: &'static [u8] = Box::leak(bytes.into_boxed_slice());
                let variable = n.contains("[wght]");
                let mut fam = vec![];
                let weights: &[u16] = if variable { &[400, 600, 700, 800, 900] } else { &[700] };
                for &w in weights {
                    if let Some(f) = make_font(data, variable.then_some(w as f32)) {
                        list.push(f);
                        fam.push((w, list.len() - 1));
                    }
                }
                if !fam.is_empty() {
                    fams.push(fam);
                }
            }
            fams
        };
        let fb_sans = load_fb(FALLBACK_SANS, &mut list);
        let fb_mono = load_fb(FALLBACK_MONO, &mut list);
        Ok(Fonts { list, inter, mono, fb_sans, fb_mono, warned: Mutex::new(HashSet::new()) })
    }

    /// CSS font-weight matching (CSS Fonts 4, §5.2).
    fn match_weight(fam: &Fam, want: u16) -> usize {
        if let Some(&(_, i)) = fam.iter().find(|(w, _)| *w == want) {
            return i;
        }
        let mut sorted = fam.clone();
        sorted.sort_by_key(|(w, _)| *w);
        let below = || sorted.iter().rev().find(|(w, _)| *w < want).map(|x| x.1);
        let above = || sorted.iter().find(|(w, _)| *w > want).map(|x| x.1);
        let pick = if (400..=500).contains(&want) {
            sorted.iter().find(|(w, _)| *w > want && *w <= 500).map(|x| x.1).or_else(below).or_else(above)
        } else if want < 400 {
            below().or_else(above)
        } else {
            above().or_else(below)
        };
        pick.unwrap_or(sorted[0].1)
    }

    pub fn primary(&self, fam: Family, weight: u16) -> usize {
        Self::match_weight(if fam == Family::Mono { &self.mono } else { &self.inter }, weight)
    }

    /// Font index used to draw `ch` (primary font, else a system fallback).
    pub fn resolve(&self, fam: Family, weight: u16, ch: char) -> usize {
        let p = self.primary(fam, weight);
        if ch.is_whitespace() || ch.is_control() || self.list[p].face.glyph_index(ch).is_some() {
            return p;
        }
        let chains: [&Vec<Fam>; 2] = if fam == Family::Mono { [&self.fb_mono, &self.fb_sans] } else { [&self.fb_sans, &self.fb_mono] };
        for chain in chains {
            for f in chain.iter() {
                let i = Self::match_weight(f, weight);
                if self.list[i].face.glyph_index(ch).is_some() {
                    return i;
                }
            }
        }
        if self.warned.lock().unwrap().insert(ch) {
            eprintln!("warning: no font has a glyph for {ch:?} (U+{:04X})", ch as u32);
        }
        p
    }

    pub fn shape(&self, font: usize, text: &str, no_ligatures: bool) -> GlyphBuffer {
        let mut buf = UnicodeBuffer::new();
        buf.push_str(text);
        buf.guess_segment_properties();
        // Browsers turn off optional ligatures when letter-spacing is set.
        let feats: Vec<Feature> = if no_ligatures {
            [b"liga", b"clig", b"dlig", b"calt"].iter().map(|t| Feature::new(Tag::from_bytes(t), 0, ..)).collect()
        } else {
            vec![]
        };
        rustybuzz::shape(&self.list[font].face, &feats, buf)
    }

    /// Append glyph `gid` at baseline origin (x, y), `size` px, to `pb`.
    pub fn outline(&self, font: usize, gid: u16, size: f32, x: f32, y: f32, pb: &mut PathBuilder) {
        let f = &self.list[font];
        let mut b = Outliner { pb, x, y, s: size / f.upm };
        f.face.outline_glyph(GlyphId(gid), &mut b);
    }
}

struct Outliner<'a> {
    pb: &'a mut PathBuilder,
    x: f32,
    y: f32,
    s: f32,
}

impl OutlineBuilder for Outliner<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.pb.move_to(self.x + x * self.s, self.y - y * self.s);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.pb.line_to(self.x + x * self.s, self.y - y * self.s);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.pb.quad_to(self.x + x1 * self.s, self.y - y1 * self.s, self.x + x * self.s, self.y - y * self.s);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.pb.cubic_to(
            self.x + x1 * self.s,
            self.y - y1 * self.s,
            self.x + x2 * self.s,
            self.y - y2 * self.s,
            self.x + x * self.s,
            self.y - y * self.s,
        );
    }
    fn close(&mut self) {
        self.pb.close();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn dump_metrics() {
        super::init().unwrap();
        for (i, f) in super::fonts().list.iter().enumerate() {
            let t = f.face.tables();
            let os2 = t.os2.map(|o| (o.typographic_ascender(), o.typographic_descender(), o.typographic_line_gap(), o.windows_ascender(), o.windows_descender(), o.use_typographic_metrics()));
            eprintln!("{i}: upm {} asc {} desc {} gap {} hhea {:?} os2 {:?}", f.upm, f.asc, f.desc, f.gap, (t.hhea.ascender, t.hhea.descender, t.hhea.line_gap), os2);
        }
    }
}
