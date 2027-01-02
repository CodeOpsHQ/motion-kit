// SPDX-License-Identifier: MIT
//! Font loading, weight matching, fallback, shaping and glyph outlines.
//!
//! Inter and JetBrains Mono are embedded in the binary (from ./fonts); a scene file can replace
//! them with its own font files (`fonts:`). Characters the fonts lack (arrows, the ▌ cursor, …)
//! fall back to embedded fallback fonts, the way Chrome did.
use anyhow::{Context, Result};
use rustybuzz::ttf_parser::{GlyphId, OutlineBuilder, Tag};
use rustybuzz::{Face, Feature, GlyphBuffer, UnicodeBuffer};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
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

static FONTS: RwLock<Option<Arc<Fonts>>> = RwLock::new(None);

/// The active font set.
pub fn fonts() -> Arc<Fonts> {
    FONTS.read().unwrap().clone().expect("fonts::init() not called")
}

/// Load the built-in fonts (once).
pub fn init() -> Result<()> {
    if FONTS.read().unwrap().is_none() {
        *FONTS.write().unwrap() = Some(Arc::new(Fonts::load(&Custom::default())?));
    }
    Ok(())
}

/// A family from files: one variable font, or (weight, file) pairs.
#[derive(Clone, Debug, PartialEq)]
pub enum CustomFamily {
    Variable(PathBuf),
    Weights(Vec<(u16, PathBuf)>),
}

/// Fonts that replace the built-in Inter (`sans`) / JetBrains Mono (`mono`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Custom {
    pub sans: Option<CustomFamily>,
    pub mono: Option<CustomFamily>,
}

static ACTIVE: Mutex<Option<Custom>> = Mutex::new(None);

/// Switch to the given custom fonts (no-op if they are already active).
pub fn configure(c: &Custom) -> Result<()> {
    let mut active = ACTIVE.lock().unwrap();
    if active.as_ref() == Some(c) && FONTS.read().unwrap().is_some() {
        return Ok(());
    }
    let f = Fonts::load(c)?;
    *FONTS.write().unwrap() = Some(Arc::new(f));
    *active = Some(c.clone());
    Ok(())
}

/// Font file bytes, read once per path and kept for the program's lifetime (fonts borrow them).
fn file_bytes(path: &Path) -> Result<&'static [u8]> {
    type Cache = HashMap<PathBuf, (std::time::SystemTime, &'static [u8])>;
    static CACHE: Mutex<Option<Cache>> = Mutex::new(None);
    let mtime = std::fs::metadata(path).and_then(|m| m.modified()).with_context(|| format!("font file {}", path.display()))?;
    let mut cache = CACHE.lock().unwrap();
    let map = cache.get_or_insert_with(HashMap::new);
    if let Some((t, b)) = map.get(path)
        && *t == mtime
    {
        return Ok(b);
    }
    let bytes = std::fs::read(path).with_context(|| format!("reading font {}", path.display()))?;
    let bytes = if bytes.starts_with(b"wOF2") {
        woff2_patched::decode::convert_woff2_to_ttf(&mut &bytes[..]).map_err(|e| anyhow::anyhow!("decoding {}: {e:?}", path.display()))?
    } else {
        bytes
    };
    let data: &'static [u8] = Box::leak(bytes.into_boxed_slice());
    map.insert(path.to_path_buf(), (mtime, data));
    Ok(data)
}

fn has_wght_axis(data: &[u8]) -> bool {
    Face::from_slice(data, 0).is_some_and(|f| f.variation_axes().into_iter().any(|a| a.tag == Tag::from_bytes(b"wght")))
}

fn load_custom(fam: &CustomFamily, list: &mut Vec<Font>) -> Result<Fam> {
    let mut out = vec![];
    match fam {
        CustomFamily::Variable(path) => {
            let data = file_bytes(path)?;
            if has_wght_axis(data) {
                for w in [100u16, 200, 300, 400, 500, 600, 700, 800, 900] {
                    list.push(make_font(data, Some(w as f32)).with_context(|| format!("parsing font {}", path.display()))?);
                    out.push((w, list.len() - 1));
                }
            } else {
                let f = make_font(data, None).with_context(|| format!("parsing font {}", path.display()))?;
                let w = f.face.tables().os2.map(|o| o.weight().to_number()).unwrap_or(400);
                list.push(f);
                out.push((w, list.len() - 1));
            }
        }
        CustomFamily::Weights(ws) => {
            for (w, path) in ws {
                let data = file_bytes(path)?;
                let var = has_wght_axis(data).then_some(*w as f32);
                list.push(make_font(data, var).with_context(|| format!("parsing font {}", path.display()))?);
                out.push((*w, list.len() - 1));
            }
        }
    }
    anyhow::ensure!(!out.is_empty(), "no fonts loaded");
    Ok(out)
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

/// Fallback fonts for characters the web fonts lack, embedded too so output is identical on every
/// machine. They reproduce what the old Chrome renders used: the full Inter (arrows) and
/// Liberation Sans (the `▌` cursor, via the default sans-serif fallback).
///
/// These TTFs are stored deflate-compressed in the binary (build.rs) and restored byte for byte
/// the first time they are needed.
static INTER_FULL: Ttf = Ttf(include_bytes!(concat!(env!("OUT_DIR"), "/InterVariable-4.1.ttf.z")), OnceLock::new());
static LIBERATION: [(u16, Ttf); 2] = [
    (400, Ttf(include_bytes!(concat!(env!("OUT_DIR"), "/LiberationSans-Regular.ttf.z")), OnceLock::new())),
    (700, Ttf(include_bytes!(concat!(env!("OUT_DIR"), "/LiberationSans-Bold.ttf.z")), OnceLock::new())),
];

/// A compressed embedded font file and its restored bytes.
struct Ttf(&'static [u8], OnceLock<&'static [u8]>);

impl Ttf {
    fn bytes(&'static self) -> &'static [u8] {
        self.1.get_or_init(|| Box::leak(miniz_oxide::inflate::decompress_to_vec(self.0).expect("embedded font is corrupt").into_boxed_slice()))
    }
}

/// The built-in font files, for the text in SVG pictures.
pub fn builtin() -> Vec<Vec<u8>> {
    let mono = EMBEDDED.iter().filter(|(_, fam, w, _)| *fam == Family::Mono && *w >= 700);
    let mut files: Vec<Vec<u8>> = mono.filter_map(|(.., bytes)| woff2_patched::decode::convert_woff2_to_ttf(&mut &bytes[..]).ok()).collect();
    files.push(INTER_FULL.bytes().to_vec());
    files.extend(LIBERATION.iter().map(|(_, f)| f.bytes().to_vec()));
    files
}

fn make_font(data: &'static [u8], wght: Option<f32>) -> Option<Font> {
    let mut face = Face::from_slice(data, 0)?;
    if let Some(w) = wght {
        face.set_variation(Tag::from_bytes(b"wght"), w);
    }
    let upm = face.units_per_em() as f32;
    let (asc, desc, gap) = (face.ascender() as f32, -(face.descender() as f32), face.line_gap() as f32);
    Some(Font { face, upm, asc, desc, gap })
}

impl Fonts {
    fn load(custom: &Custom) -> Result<Fonts> {
        let mut list = vec![];
        let (mut inter, mut mono) = (vec![], vec![]);
        for (name, fam, w, bytes) in EMBEDDED {
            let replaced = match fam {
                Family::Inter => custom.sans.is_some(),
                Family::Mono => custom.mono.is_some(),
            };
            if replaced {
                continue;
            }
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
        if let Some(f) = &custom.sans {
            inter = load_custom(f, &mut list).context("fonts.sans")?;
        }
        if let Some(f) = &custom.mono {
            mono = load_custom(f, &mut list).context("fonts.mono")?;
        }
        let mut inter_full = vec![];
        for w in [400u16, 500, 600, 700, 800, 900] {
            list.push(make_font(INTER_FULL.bytes(), Some(w as f32)).context("parsing InterVariable")?);
            inter_full.push((w, list.len() - 1));
        }
        let mut liberation = vec![];
        for (w, bytes) in &LIBERATION {
            list.push(make_font(bytes.bytes(), None).context("parsing Liberation Sans")?);
            liberation.push((*w, list.len() - 1));
        }
        // Chrome's per-family fallback: Inter text found the system Inter; text in the JBM family
        // fell through to the default sans-serif (Liberation Sans).
        let fb_sans = vec![inter_full.clone(), liberation.clone()];
        let fb_mono = vec![liberation, inter_full];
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

    /// Font index used to draw `ch` (primary font, else an embedded fallback).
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


