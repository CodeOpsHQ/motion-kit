// SPDX-License-Identifier: MIT
//! Scene files: YAML, TOML or RON (picked by extension), one data model (`model.rs`), number
//! expressions (`expr.rs`), and the builder that turns them into renderable scenes (`build.rs`).
mod build;
pub mod expr;
mod fit;
pub mod model;

use crate::paint::{Rgba, TRANSPARENT, hex, rgba};
use anyhow::{Context, Result, anyhow, bail};
use std::path::{Path, PathBuf};

pub use build::Loaded;

/// Read and validate a scene file, and build its scenes.
pub fn load(path: &Path) -> Result<Loaded> {
    let src = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let file = parse(path, &src)?;
    let dir: PathBuf = path.parent().map(Path::to_path_buf).unwrap_or_default();
    build::build(file, &dir).map_err(|e| anyhow!("{}: {e}", path.display()))
}

/// For the tests in other modules.
#[cfg(test)]
pub fn build_file(file: model::SceneFile) -> Result<Loaded, String> {
    build::build(file, Path::new("."))
}

/// Parse only (used by `motion check` and by `load`).
pub fn parse(path: &Path, src: &str) -> Result<model::SceneFile> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let r: Result<model::SceneFile, String> = match ext.as_str() {
        // `- node: {…}` (a one-key map) instead of YAML tags (`- !node {…}`) for enum variants
        "yaml" | "yml" => serde_norway::with::singleton_map_recursive::deserialize(serde_norway::Deserializer::from_str(src)).map_err(|e| e.to_string()),
        "toml" => toml::from_str(src).map_err(|e| e.to_string()),
        "ron" => ron::Options::default()
            .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME | ron::extensions::Extensions::UNWRAP_VARIANT_NEWTYPES)
            .from_str(src)
            .map_err(|e| e.to_string()),
        _ => bail!("{}: unknown scene file type (use .yaml, .yml, .toml or .ron)", path.display()),
    };
    r.map_err(|e| anyhow!("{}: {}", path.display(), with_suggestion(&e)))
}

/// Closest candidate by edit distance (for "did you mean …?" hints).
pub fn suggest<'a>(word: &str, candidates: &[&'a str]) -> Option<&'a str> {
    let w = word.to_ascii_lowercase();
    candidates
        .iter()
        .map(|c| (levenshtein(&w, &c.to_ascii_lowercase()), *c))
        .filter(|(d, c)| *d <= 2.max(c.len() / 3))
        .min_by_key(|(d, _)| *d)
        .map(|(_, c)| c)
}

fn levenshtein(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + usize::from(a[i - 1] != b[j - 1]));
        }
        prev = cur;
    }
    prev[b.len()]
}

/// Add "(did you mean `x`?)" to serde's "unknown field / variant `y`, expected one of …" errors.
fn with_suggestion(msg: &str) -> String {
    let lower = msg.to_ascii_lowercase();
    let Some(k) = ["unknown field `", "unknown variant `", "field named `", "variant named `"].iter().find_map(|p| lower.find(p).map(|i| i + p.len())) else {
        return msg.to_string();
    };
    let Some(end) = msg[k..].find('`') else { return msg.to_string() };
    let bad = &msg[k..k + end];
    let Some(exp) = lower[k..].find("expected").map(|i| k + i) else { return msg.to_string() };
    let cands: Vec<&str> = msg[exp..].split('`').skip(1).step_by(2).collect();
    match suggest(bad, &cands) {
        Some(s) => format!("{} (did you mean `{s}`?)", msg.trim_end()),
        None => msg.to_string(),
    }
}

/// Named palette + parser for color strings.
pub struct Palette {
    names: Vec<(String, Rgba)>,
}

impl Palette {
    /// Built-in palette with the file's `colors:` applied. Overriding a built-in name (or its
    /// alias, e.g. `green`) changes the theme color the helpers use too.
    pub fn new(custom: &indexmap::IndexMap<String, String>) -> Result<(Palette, crate::theme::Theme), String> {
        use crate::theme::Theme;
        let mut theme = Theme::default();
        let mut extra: Vec<(String, Rgba)> = vec![];
        for (k, v) in custom {
            let p = Palette { names: theme.named().into_iter().chain(extra.iter().cloned()).collect() };
            let c = p.parse(v).map_err(|e| format!("colors.{k}: {e}"))?;
            match Theme::canonical(k) {
                Some(canon) => theme.set_canonical(canon, c),
                None => {
                    extra.retain(|(n, _)| n != k);
                    extra.push((k.clone(), c));
                }
            }
        }
        crate::theme::set_extra(extra.clone());
        Ok((Palette { names: theme.named().into_iter().chain(extra).collect() }, theme))
    }

    pub fn get(&self, name: &str) -> Option<Rgba> {
        self.names.iter().find(|(n, _)| n == name).map(|(_, c)| *c)
    }

    /// `g`, `green`, custom names, `#RRGGBB`, `#RRGGBBAA`, `rgba(r,g,b,a)`, `rgb(r,g,b)`, `transparent`.
    pub fn parse(&self, s: &str) -> Result<Rgba, String> {
        let t = s.trim();
        if let Some(c) = self.get(t) {
            return Ok(c);
        }
        if t.eq_ignore_ascii_case("transparent") {
            return Ok(TRANSPARENT);
        }
        if let Some(h) = t.strip_prefix('#') {
            let v = u32::from_str_radix(h, 16).map_err(|_| format!("bad hex color {s:?}"))?;
            return match h.len() {
                6 => Ok(hex(v)),
                8 => Ok(hex(v >> 8).alpha((v & 0xFF) as f32 / 255.0)),
                3 => {
                    let (r, g, b) = ((v >> 8) & 0xF, (v >> 4) & 0xF, v & 0xF);
                    Ok(hex(((r * 17) << 16) | ((g * 17) << 8) | (b * 17)))
                }
                _ => Err(format!("bad hex color {s:?} (use #RRGGBB or #RRGGBBAA)")),
            };
        }
        let lower = t.to_ascii_lowercase();
        if let Some(inner) = lower.strip_prefix("rgba(").or_else(|| lower.strip_prefix("rgb(")).and_then(|r| r.strip_suffix(')')) {
            let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
            let byte = |p: &str| p.parse::<f32>().ok().filter(|v| (0.0..=255.0).contains(v)).map(|v| v.round() as u8);
            if let (3 | 4, Some(r), Some(g), Some(b)) = (parts.len(), byte(parts[0]), parts.get(1).and_then(|p| byte(p)), parts.get(2).and_then(|p| byte(p))) {
                let a = if parts.len() == 4 { parts[3].parse::<f32>().map_err(|_| format!("bad alpha in {s:?}"))? } else { 1.0 };
                return Ok(rgba(r, g, b, a.clamp(0.0, 1.0)));
            }
            return Err(format!("bad color {s:?} (use rgba(r, g, b, a))"));
        }
        let names: Vec<&str> = self.names.iter().map(|(n, _)| n.as_str()).collect();
        let hint = suggest(t, &names).map(|n| format!(" (did you mean `{n}`?)")).unwrap_or_default();
        Err(format!("unknown color {s:?}{hint}; use a palette name ({}), #RRGGBB or rgba(…)", names.join(", ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn suggestions() {
        let m = with_suggestion("unknown field `colr`, expected one of `x`, `y`, `color`, `size`");
        assert!(m.ends_with("(did you mean `color`?)"), "{m}");
        assert_eq!(suggest("nod", &["node", "text", "card"]), Some("node"));
        assert_eq!(suggest("zzzzzz", &["node"]), None);
    }
}
