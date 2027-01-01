// SPDX-License-Identifier: MIT
//! Rich text: a tiny HTML-ish markup parser and a CSS-like line layout.
//!
//! Supported markup (all the scenes need): `<span class="g o b w gr mono">`,
//! `<span style="font-family:…;font-weight:…;font-size:…px;color:#…">`, `<br>`,
//! `<span data-anim="blink" data-in="…">` (animated run), entities `&gt; &lt; &amp; &nbsp; &quot;`.
use crate::fonts::{Family, fonts};
use crate::paint::{Rgba, hex};
use crate::theme::theme;
use std::sync::atomic::{AtomicU32, Ordering};
use tiny_skia::{Path, PathBuilder};

/// Device pixels per CSS px of the output (1 = 1080p, 2 = 4K). Chrome lays text out in device
/// pixels (zoom-for-DSF), so font metrics and baselines are rounded at this resolution.
static SCALE: AtomicU32 = AtomicU32::new(0x3f80_0000); // 1.0f32

pub fn set_scale(s: f32) {
    SCALE.store(s.to_bits(), Ordering::Relaxed);
}

/// Floor glyph advances to whole device pixels at every scale (what Chrome 131 does for the
/// intro's text; the scene renders were matched against an older Chrome that kept sub-pixel
/// advances above 1x). Off by default.
static DEVICE_ADVANCES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_device_advances(on: bool) {
    DEVICE_ADVANCES.store(on, Ordering::Relaxed);
}

pub fn scale() -> f32 {
    f32::from_bits(SCALE.load(Ordering::Relaxed))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TStyle {
    pub family: Family,
    pub weight: u16,
    pub size: f32,
    pub color: Rgba,
    pub ls: f32,
    /// Line-height multiplier; `None` = `normal` (font metrics).
    pub lh: Option<f32>,
    /// 0 = plain text, 1 = blinking run.
    pub tag: u8,
    pub tag_in: f32,
}

impl TStyle {
    pub fn new(family: Family, weight: u16, size: f32, color: Rgba) -> TStyle {
        TStyle { family, weight, size, color, ls: 0.0, lh: None, tag: 0, tag_in: 0.0 }
    }
}

#[derive(Clone, Debug)]
pub enum Item {
    Text(String, TStyle),
    Br,
}

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let pat = format!("{name}=\"");
    let i = tag.find(&pat)? + pat.len();
    let j = tag[i..].find('"')? + i;
    Some(&tag[i..j])
}

fn class_color(cls: &str) -> Option<Rgba> {
    Some(match cls {
        "g" => theme().g,
        "o" => theme().o,
        "b" => theme().b,
        "w" => theme().w,
        "gr" => theme().gr,
        _ => return crate::theme::extra(cls),
    })
}

fn parse_color(v: &str) -> Option<Rgba> {
    let v = v.trim();
    let h = v.strip_prefix('#')?;
    let n = u32::from_str_radix(h, 16).ok()?;
    match h.len() {
        6 => Some(hex(n)),
        3 => {
            let (r, g, b) = ((n >> 8) & 0xF, (n >> 4) & 0xF, n & 0xF);
            Some(hex((r * 17) << 16 | (g * 17) << 8 | (b * 17)))
        }
        _ => None,
    }
}

fn apply_span(tag: &str, st: &mut TStyle) {
    if let Some(cls) = attr(tag, "class") {
        for cl in cls.split_whitespace() {
            if cl == "mono" {
                st.family = Family::Mono;
            } else if let Some(col) = class_color(cl) {
                st.color = col;
            }
        }
    }
    if let Some(style) = attr(tag, "style") {
        for decl in style.split(';') {
            let Some((k, v)) = decl.split_once(':') else { continue };
            let v = v.trim();
            match k.trim() {
                "font-family" => {
                    st.family = if v.contains("JBM") || v.contains("mono") { Family::Mono } else { Family::Inter };
                }
                "font-weight" => {
                    if let Ok(w) = v.parse() {
                        st.weight = w
                    }
                }
                "font-size" => {
                    if let Ok(s) = v.trim_end_matches("px").parse() {
                        st.size = s
                    }
                }
                "color" => {
                    if let Some(col) = parse_color(v) {
                        st.color = col
                    }
                }
                "letter-spacing" => {
                    if let Ok(s) = v.trim_end_matches("px").parse() {
                        st.ls = s
                    }
                }
                _ => {}
            }
        }
    }
    if attr(tag, "data-anim") == Some("blink") {
        st.tag = 1;
        st.tag_in = attr(tag, "data-in").and_then(|v| v.parse().ok()).unwrap_or(0.0);
    }
}

fn entity(name: &str) -> Option<char> {
    Some(match name {
        "gt" => '>',
        "lt" => '<',
        "amp" => '&',
        "nbsp" => '\u{a0}',
        "quot" => '"',
        "apos" => '\'',
        "middot" => '·',
        "rarr" => '→',
        "larr" => '←',
        _ => {
            let n = name.strip_prefix('#')?;
            let v = if let Some(h) = n.strip_prefix('x') { u32::from_str_radix(h, 16).ok()? } else { n.parse().ok()? };
            char::from_u32(v)?
        }
    })
}

pub fn parse(src: &str, base: &TStyle) -> Vec<Item> {
    let mut items = vec![];
    let mut stack = vec![*base];
    let mut cur = String::new();
    let mut i = 0;
    let b = src.as_bytes();
    let flush = |cur: &mut String, items: &mut Vec<Item>, st: &TStyle| {
        if !cur.is_empty() {
            items.push(Item::Text(std::mem::take(cur), *st));
        }
    };
    while i < src.len() {
        match b[i] {
            b'<' => {
                let Some(j) = src[i..].find('>').map(|j| j + i) else {
                    cur.push('<');
                    i += 1;
                    continue;
                };
                let tag = src[i + 1..j].trim();
                flush(&mut cur, &mut items, stack.last().unwrap());
                let name: String = tag.trim_start_matches('/').chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
                if tag.starts_with('/') {
                    if stack.len() > 1 {
                        stack.pop();
                    }
                } else if name == "br" {
                    items.push(Item::Br);
                } else if !tag.ends_with('/') {
                    let mut st = *stack.last().unwrap();
                    if name == "span" {
                        apply_span(tag, &mut st);
                    }
                    stack.push(st);
                }
                i = j + 1;
            }
            b'&' => {
                let end = src[i..].find(';').map(|j| j + i).filter(|&j| j - i <= 10);
                match end.and_then(|j| entity(&src[i + 1..j]).map(|c| (c, j))) {
                    Some((ch, j)) => {
                        cur.push(ch);
                        i = j + 1;
                    }
                    None => {
                        cur.push('&');
                        i += 1;
                    }
                }
            }
            _ => {
                let ch = src[i..].chars().next().unwrap();
                cur.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    flush(&mut cur, &mut items, stack.last().unwrap());
    items
}

/// The text without its markup, on one line.
pub fn plain(src: &str) -> String {
    let st = TStyle::new(Family::Mono, 400, 10.0, theme().w);
    let text: String = parse(src, &st).iter().map(|it| if let Item::Text(s, _) = it { s.as_str() } else { " " }).collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// One positioned glyph; (x, y) is the baseline origin relative to the text box top-left.
#[derive(Clone, Copy, Debug)]
pub struct Glyph {
    pub font: usize,
    pub gid: u16,
    pub size: f32,
    pub x: f32,
    pub y: f32,
    pub color: Rgba,
    pub tag: u8,
    pub tag_in: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Layout {
    pub glyphs: Vec<Glyph>,
    pub w: f32,
    pub h: f32,
}

pub struct Flow {
    /// Explicit CSS width (also the wrap width).
    pub width: Option<f32>,
    /// Width available for shrink-to-fit / wrapping when `width` is None.
    pub avail: f32,
    pub nowrap: bool,
    pub center: bool,
}

struct Tok {
    glyphs: Vec<Glyph>, // x relative to token start, y = 0 (baseline)
    w: f32,
    space: bool,
    /// Styles in this token with the font each run was drawn with (for line metrics).
    styles: Vec<(TStyle, usize)>,
}

/// A shaped glyph with the index of its source character and its advance (incl. letter-spacing).
struct SGlyph {
    g: Glyph,
    ci: usize,
    adv: f32,
}

/// Shape a whole hard line at once (Chrome shapes across spaces and element boundaries, so
/// kerning around spaces and between differently colored spans is kept).
fn shape_line(chars: &[(char, TStyle)]) -> Vec<SGlyph> {
    let f = fonts();
    let mut out = vec![];
    // Chrome on Linux positions glyphs at sub-pixel precision only when the device scale is > 1;
    // at 1x, advances are rounded to whole pixels.
    let snap = scale() <= 1.0;
    // Chrome shapes across element boundaries when the font is the same (a color change does not
    // break kerning or ligatures), so runs are split only on font-affecting properties.
    let same_font = |a: &TStyle, b: &TStyle| a.family == b.family && a.weight == b.weight && a.size == b.size && a.ls == b.ls;
    let mut i = 0;
    while i < chars.len() {
        let st = chars[i].1;
        let font = f.resolve(st.family, st.weight, chars[i].0);
        let mut j = i + 1;
        while j < chars.len() && same_font(&chars[j].1, &st) && f.resolve(st.family, st.weight, chars[j].0) == font {
            j += 1;
        }
        let run = &chars[i..j];
        let s: String = run.iter().map(|c| c.0).collect();
        // byte offset -> index in `run`, to give each glyph the style of its source character
        let mut byte_to_char = vec![0usize; s.len() + 1];
        for (ci, (bi, ch)) in s.char_indices().enumerate() {
            byte_to_char[bi..bi + ch.len_utf8()].fill(ci);
        }
        let buf = f.shape(font, &s, st.ls != 0.0);
        let k = st.size / f.list[font].upm;
        for (info, pos) in buf.glyph_infos().iter().zip(buf.glyph_positions()) {
            let ci = byte_to_char[info.cluster as usize];
            let cst = run[ci].1;
            let adv = pos.x_advance as f32 * k;
            out.push(SGlyph {
                g: Glyph {
                    font,
                    gid: info.glyph_id as u16,
                    size: st.size,
                    x: pos.x_offset as f32 * k,
                    y: -(pos.y_offset as f32) * k,
                    color: cst.color,
                    tag: cst.tag,
                    tag_in: cst.tag_in,
                },
                ci: i + ci,
                adv: if snap {
                    adv.round()
                } else if DEVICE_ADVANCES.load(Ordering::Relaxed) {
                    (adv * scale()).floor() / scale()
                } else {
                    adv
                } + st.ls,
            });
        }
        i = j;
    }
    out
}

/// The glyphs of characters [a, b) of a shaped line as a token.
fn make_tok(line: &[(char, TStyle)], shaped: &[SGlyph], a: usize, b: usize, space: bool) -> Tok {
    let mut glyphs = vec![];
    let mut styles: Vec<(TStyle, usize)> = vec![];
    let mut x = 0.0;
    for sg in shaped.iter().filter(|sg| sg.ci >= a && sg.ci < b) {
        glyphs.push(Glyph { x: x + sg.g.x, ..sg.g });
        x += sg.adv;
        let key = (line[sg.ci].1, sg.g.font);
        if !styles.contains(&key) {
            styles.push(key);
        }
    }
    Tok { glyphs, w: x, space, styles }
}

/// (above-baseline, below-baseline) of an inline box with this style drawn in `font`, matching
/// Chrome (Linux) as measured against the reference renders:
/// - layout is in CSS px; ascent/descent/line-gap are rounded at the CSS font size;
/// - with sub-pixel glyph positioning (device scale > 1) a rounded-down descent borrows one pixel
///   from the ascent. The references show this for Inter but not for JetBrains Mono, so it is
///   applied per family;
/// - the half-leading is floored.
fn metrics(st: &TStyle, font: usize) -> (f32, f32) {
    let f = fonts();
    let font = &f.list[font];
    let k = st.size / font.upm;
    let (ea, ed) = (font.asc * k, font.desc * k);
    let (mut asc, mut desc, gap) = (ea.round(), ed.round(), (font.gap * k).round());
    if st.family == Family::Inter && scale() > 1.0 && desc < ed && asc >= 1.0 {
        asc -= 1.0;
        desc += 1.0;
    }
    let lh = match st.lh {
        Some(m) => m * st.size,
        None => asc + desc + gap,
    };
    let above = asc + ((lh - (asc + desc)) / 2.0).floor();
    (above, lh - above)
}

pub fn layout(items: &[Item], base: &TStyle, flow: &Flow) -> Layout {
    // 1. hard lines of (char, style), with CSS white-space collapsing
    let mut lines: Vec<Vec<(char, TStyle)>> = vec![vec![]];
    for it in items {
        match it {
            Item::Br => lines.push(vec![]),
            Item::Text(s, st) => {
                let line = lines.last_mut().unwrap();
                for ch in s.chars() {
                    let ch = if matches!(ch, ' ' | '\n' | '\t' | '\r') { ' ' } else { ch };
                    if ch == ' ' && line.last().is_none_or(|l| l.0 == ' ') {
                        continue;
                    }
                    line.push((ch, *st));
                }
            }
        }
    }
    let wrap_w = if flow.nowrap { f32::INFINITY } else { flow.width.unwrap_or(flow.avail) };
    // 2. tokens -> wrapped visual lines
    struct VLine {
        toks: Vec<Tok>,
        w: f32,
    }
    let mut vlines: Vec<VLine> = vec![];
    for mut hl in lines {
        while hl.last().is_some_and(|c| c.0 == ' ') {
            hl.pop();
        }
        let shaped = shape_line(&hl);
        let mut toks: Vec<Tok> = vec![];
        let mut i = 0;
        while i < hl.len() {
            let sp = hl[i].0 == ' ';
            let mut j = i + 1;
            while j < hl.len() && (hl[j].0 == ' ') == sp && !sp {
                j += 1;
            }
            toks.push(make_tok(&hl, &shaped, i, j, sp));
            i = j;
        }
        let mut cur = VLine { toks: vec![], w: 0.0 };
        let mut pending: Option<Tok> = None;
        for t in toks {
            if t.space {
                pending = Some(t);
                continue;
            }
            let sp_w = pending.as_ref().map_or(0.0, |p| p.w);
            if !cur.toks.is_empty() && cur.w + sp_w + t.w > wrap_w + 0.01 {
                vlines.push(std::mem::replace(&mut cur, VLine { toks: vec![], w: 0.0 }));
                pending = None;
            }
            if let Some(p) = pending.take()
                && !cur.toks.is_empty()
            {
                cur.w += p.w;
                cur.toks.push(p);
            }
            cur.w += t.w;
            cur.toks.push(t);
        }
        vlines.push(cur);
    }
    // 3. box width
    let max_w = vlines.iter().map(|l| l.w).fold(0.0, f32::max);
    let box_w = flow.width.unwrap_or(max_w.min(flow.avail));
    // 4. position
    let f = fonts();
    let strut = metrics(base, f.primary(base.family, base.weight));
    let mut out = Layout { glyphs: vec![], w: box_w, h: 0.0 };
    let mut top = 0.0;
    for l in &vlines {
        let (mut above, mut below) = strut;
        for t in &l.toks {
            for (st, font) in &t.styles {
                // With `line-height: normal`, fallback fonts used on the line count too.
                let primary = f.primary(st.family, st.weight);
                if *font != primary && st.lh.is_some() {
                    continue;
                }
                let (a, b) = metrics(st, if st.lh.is_some() { primary } else { *font });
                above = above.max(a);
                below = below.max(b);
            }
        }
        let base_y = top + above;
        let mut x = if flow.center && l.w <= box_w { (box_w - l.w) / 2.0 } else { 0.0 };
        for t in &l.toks {
            for g in &t.glyphs {
                out.glyphs.push(Glyph { x: x + g.x, y: base_y + g.y, ..*g });
            }
            x += t.w;
        }
        top += above + below;
    }
    out.h = top;
    out
}

/// Glyph outlines as paths (in CSS px, offset by (ox, oy)), one per color.
/// `tag` selects which runs to include (0 = plain text).
pub fn glyph_paths(l: &Layout, ox: f32, oy: f32, tag: u8) -> Vec<(Path, Rgba)> {
    let f = fonts();
    let mut groups: Vec<(Rgba, PathBuilder)> = vec![];
    for g in l.glyphs.iter().filter(|g| g.tag == tag) {
        let idx = match groups.iter().position(|(c, _)| *c == g.color) {
            Some(i) => i,
            None => {
                groups.push((g.color, PathBuilder::new()));
                groups.len() - 1
            }
        };
        // Chrome pixel-snaps the text box (in CSS px, before the device scale) and adds the
        // integer ascent, so baselines land on whole CSS pixels.
        let by = (oy + g.y).round();
        f.outline(g.font, g.gid, g.size, ox + g.x, by, &mut groups[idx].1);
    }
    groups.into_iter().filter_map(|(c, pb)| pb.finish().map(|p| (p, c))).collect()
}
