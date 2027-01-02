// SPDX-License-Identifier: MIT
//! Scene file -> renderable scenes, by calling the same helpers the Rust scenes used.
use super::{Palette, fit};
use super::expr::Env;
use super::model::*;
use crate::helpers::{self as h, Icon as HIcon, O, o};
use crate::paint::{self, Rgba};
use crate::picture::Picture;
use crate::scene::{Els, Scene};
use crate::background::{Base, BgOpts};
use crate::syntax::{self, Lang};
use crate::theme::WindowColors;
use crate::captions;
use crate::code;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A loaded scene file: settings + scenes ready to render.
pub struct Loaded {
    /// Canvas size in CSS px.
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub scenes: Vec<Scene>,
    pub bg: BgOpts,
    /// Texts that are too long for their place (`motion check` prints them).
    pub warnings: Vec<String>,
    /// The files that `code`, `image` and `captions` elements show (`motion watch` follows them too).
    pub files: Vec<PathBuf>,
}

pub fn build(file: SceneFile, dir: &Path) -> Result<Loaded, String> {
    let (width, height) = match &file.size {
        None => (1920, 1080),
        Some(s) => parse_size(s)?,
    };
    let fps = file.fps.unwrap_or(30);
    if !(1..=240).contains(&fps) {
        return Err(format!("fps: {fps} is out of range (1–240)"));
    }
    let (palette, theme) = Palette::new(&file.colors)?;
    crate::theme::set_theme(theme);
    crate::theme::set_canvas(width as f32, height as f32);
    let fonts = custom_fonts(file.fonts.as_ref(), dir)?;
    crate::fonts::configure(&fonts).map_err(|e| format!("{e:#}"))?;
    let bg = background(file.background.as_ref(), &palette, &file.vars, width, height)?;
    let mut scenes = vec![];
    let mut warnings = vec![];
    let files = RefCell::new(vec![]);
    let mut seen = std::collections::HashSet::new();
    for sd in &file.scenes {
        if !seen.insert(sd.name.as_str()) {
            return Err(format!("scene name {:?} is used twice", sd.name));
        }
        if sd.name.is_empty() || sd.name.contains(['/', '\\']) {
            return Err(format!("scene name {:?} must be a plain file name", sd.name));
        }
        let env = Env::new(&file.vars, Some(&sd.vars), width as f64, height as f64);
        let cx = Cx { env: &env, pal: &palette, dir, files: &files, code_theme: file.code_theme };
        let mut els = Els::new();
        let mut dur_default = None;
        if let Some(ch) = &sd.chapter {
            let (d, e) = h::chapter_card(ch.n, &ch.title, &ch.sub);
            els += e;
            dur_default = Some(d);
        }
        let chapter = els.0.len();
        let mut starts = vec![];
        for (i, el) in sd.elements.iter().enumerate() {
            starts.push(els.0.len());
            els += cx.element(el).map_err(|e| format!("scene {:?}, element {} ({}): {e}", sd.name, i + 1, el.kind()))?;
        }
        let dur = match &sd.dur {
            Some(n) => env.eval(n).map_err(|e| format!("scene {:?}, dur: {e}", sd.name))? as f32,
            None => dur_default.ok_or_else(|| format!("scene {:?}: `dur` (length in seconds) is required", sd.name))?,
        };
        if dur <= 0.0 {
            return Err(format!("scene {:?}: dur must be positive", sd.name));
        }
        let ends = starts.iter().skip(1).copied().chain([els.0.len()]);
        let placed: Vec<fit::Placed> = sd.elements.iter().zip(starts.iter().copied().zip(ends)).map(|(el, (a, b))| fit::Placed { el, els: &els.0[a..b] }).collect();
        warnings.extend(fit::check(&sd.name, &els.0[..chapter], &placed, (width as f32, height as f32), dur));
        scenes.push(Scene { name: sd.name.clone(), dur, els });
    }
    if scenes.is_empty() {
        return Err("the file has no scenes".into());
    }
    Ok(Loaded { width, height, fps, scenes, bg, warnings, files: files.into_inner() })
}

fn parse_size(s: &str) -> Result<(u32, u32), String> {
    let bad = || format!("size: {s:?} must look like \"1920x1080\"");
    let (w, hh) = s.trim().split_once(['x', 'X', '×']).ok_or_else(bad)?;
    let (w, hh): (u32, u32) = (w.trim().parse().map_err(|_| bad())?, hh.trim().parse().map_err(|_| bad())?);
    if !(16..=8192).contains(&w) || !(16..=8192).contains(&hh) || w % 2 == 1 || hh % 2 == 1 {
        return Err(format!("size: {w}x{hh} must be even numbers between 16 and 8192"));
    }
    Ok((w, hh))
}

struct Cx<'a> {
    env: &'a Env<'a>,
    pal: &'a Palette,
    /// The folder of the scene file.
    dir: &'a Path,
    files: &'a RefCell<Vec<PathBuf>>,
    code_theme: Option<CodeTheme>,
}

type R<T> = Result<T, String>;

impl Cx<'_> {
    fn n(&self, field: &str, v: &Num) -> R<f32> {
        self.env.eval(v).map(|x| x as f32).map_err(|e| format!("field {field}: {e}"))
    }
    fn on(&self, field: &str, v: &Option<Num>) -> R<Option<f32>> {
        v.as_ref().map(|v| self.n(field, v)).transpose()
    }
    fn c(&self, field: &str, v: &str) -> R<Rgba> {
        self.pal.parse(v).map_err(|e| format!("field {field}: {e}"))
    }
    fn oc(&self, field: &str, v: &Option<String>) -> R<Option<Rgba>> {
        v.as_ref().map(|v| self.c(field, v)).transpose()
    }
    fn pt(&self, field: &str, p: &[Num]) -> R<[f32; 2]> {
        match p {
            [x, y] => Ok([self.n(field, x)?, self.n(field, y)?]),
            _ => Err(format!("field {field}: a point is [x, y] (2 numbers), got {} values", p.len())),
        }
    }

    /// Shared animation fields -> option builder.
    fn anim(&self, mut opt: O, tin: &Option<Num>, anim: Option<AnimName>, dur: &Option<Num>, out: &Option<Num>) -> R<O> {
        if let Some(t) = self.on("in", tin)? {
            opt = opt.at(t);
        }
        opt = match anim {
            None => opt,
            Some(AnimName::Up) => opt.up(),
            Some(AnimName::Left) => opt.left(),
            Some(AnimName::Pop) => opt.pop(),
            Some(AnimName::Fade) => opt.fade(),
            Some(AnimName::Wipe) => opt.wipe(),
            Some(AnimName::Spin) => opt.spin(),
        };
        if let Some(d) = self.on("dur", dur)? {
            opt = opt.dur(d);
        }
        if let Some(t) = self.on("out", out)? {
            opt = opt.out(t);
        }
        Ok(opt)
    }

    fn element(&self, el: &Element) -> R<Els> {
        Ok(match el {
            Element::Text(t) => {
                let mut opt = o();
                if let Some(v) = self.on("size", &t.size)? {
                    opt = opt.size(v);
                }
                if let Some(v) = self.on("weight", &t.weight)? {
                    opt = opt.weight(weight(v)?);
                }
                if t.mono == Some(true) {
                    opt = opt.mono();
                }
                if let Some(c) = self.oc("color", &t.color)? {
                    opt = opt.color(c);
                }
                if let Some(v) = self.on("w", &t.w)? {
                    opt = opt.w(v);
                }
                if t.center == Some(true) {
                    opt = opt.center();
                }
                if let Some(v) = self.on("ls", &t.ls)? {
                    opt = opt.ls(v);
                }
                if let Some(v) = self.on("lh", &t.lh)? {
                    opt = opt.lh(v);
                }
                if t.nowrap == Some(true) {
                    opt = opt.nowrap();
                }
                if let Some(s) = &t.stroke {
                    opt = opt.text_stroke(self.n("stroke.width", &s.width)?, self.c("stroke.color", &s.color)?);
                }
                if let Some(g) = &t.glow {
                    opt = opt.text_glow(self.n("glow.blur", &g.blur)?, self.c("glow.color", &g.color)?);
                }
                let opt = self.anim(opt, &t.tin, t.anim, &t.dur, &t.out)?;
                h::txt(self.n("x", &t.x)?, self.n("y", &t.y)?, &t.text, opt)
            }
            Element::Label(s) => h::label(s),
            Element::Title(t) => {
                let mut opt = o();
                if let Some(v) = self.on("x", &t.x)? {
                    opt = opt.x(v);
                }
                if let Some(v) = self.on("y", &t.y)? {
                    opt = opt.y(v);
                }
                if let Some(v) = self.on("size", &t.size)? {
                    opt = opt.size(v);
                }
                if let Some(v) = self.on("w", &t.w)? {
                    opt = opt.w(v);
                }
                if t.center == Some(true) {
                    opt = opt.center();
                }
                if let Some(c) = self.oc("color", &t.color)? {
                    opt = opt.color(c);
                }
                if let Some(v) = self.on("in", &t.tin)? {
                    opt = opt.at(v);
                }
                h::title(&t.text, opt)
            }
            Element::Node(nd) => {
                let mut opt = o();
                if let Some(v) = self.on("tsize", &nd.tsize)? {
                    opt = opt.tsize(v);
                }
                if let Some(c) = self.oc("tcolor", &nd.tcolor)? {
                    opt = opt.tcolor(c);
                }
                if let Some(v) = self.on("ssize", &nd.ssize)? {
                    opt = opt.ssize(v);
                }
                if nd.dashed == Some(true) {
                    opt = opt.dashed();
                }
                if nd.glow == Some(true) {
                    opt = opt.glow();
                }
                let opt = self.anim(opt, &nd.tin, nd.anim, &nd.dur, &nd.out)?;
                let color = self.oc("color", &nd.color)?.unwrap_or(crate::theme::theme().line);
                let (x, y, w, hh) = (self.n("x", &nd.x)?, self.n("y", &nd.y)?, self.n("w", &nd.w)?, self.n("h", &nd.h)?);
                h::node(x, y, w, hh, &nd.title, nd.sub.as_deref().unwrap_or(""), color, opt)
            }
            Element::Card(cd) => {
                let mut opt = o();
                if let Some(c) = self.oc("bg", &cd.bg)? {
                    opt = opt.bg(c);
                }
                let opt = self.anim(opt, &cd.tin, cd.anim, &cd.dur, &cd.out)?;
                let color = self.oc("color", &cd.color)?.unwrap_or(crate::theme::theme().line);
                h::card(self.n("x", &cd.x)?, self.n("y", &cd.y)?, self.n("w", &cd.w)?, self.n("h", &cd.h)?, color, opt)
            }
            Element::Chip(cp) => {
                let mut opt = o();
                if cp.fill == Some(true) {
                    opt = opt.fill();
                }
                if let Some(v) = self.on("w", &cp.w)? {
                    opt = opt.w(v);
                }
                if let Some(v) = self.on("size", &cp.size)? {
                    opt = opt.size(v);
                }
                let opt = self.anim(opt, &cp.tin, cp.anim, &cp.dur, &cp.out)?;
                let color = self.oc("color", &cp.color)?.unwrap_or(crate::theme::theme().g);
                h::chip(self.n("x", &cp.x)?, self.n("y", &cp.y)?, self.n("h", &cp.h)?, &cp.text, color, opt)
            }
            Element::Codebox(cb) => {
                let mut opt = o();
                if let Some(v) = self.on("size", &cb.size)? {
                    opt = opt.size(v);
                }
                if cb.center == Some(true) {
                    opt = opt.center();
                }
                if let Some(c) = self.oc("color", &cb.color)? {
                    opt = opt.color(c);
                }
                let opt = self.anim(opt, &cb.tin, cb.anim, &cb.dur, &cb.out)?;
                h::codebox(self.n("x", &cb.x)?, self.n("y", &cb.y)?, self.n("w", &cb.w)?, self.n("h", &cb.h)?, &cb.text, opt)
            }
            Element::Code(cd) => {
                let opt = self.anim(o(), &cd.tin, cd.anim, &cd.dur, &cd.out)?;
                code::code(&self.code(cd)?, opt)
            }
            Element::Keys(ks) => {
                if ks.keys.is_empty() || ks.keys.iter().any(|k| k.trim().is_empty()) {
                    return Err("field keys: give at least one key, and a name for every key, e.g. [\"Ctrl\", \"B\"]".into());
                }
                let mut opt = self.anim(o(), &ks.tin, None, &None, &ks.out)?;
                if let Some(v) = self.on("x", &ks.x)? {
                    opt = opt.x(v);
                }
                if let Some(v) = self.on("size", &ks.size)? {
                    opt = opt.size(v);
                }
                let color = self.oc("color", &ks.color)?.unwrap_or(crate::theme::theme().g);
                h::keys(self.n("y", &ks.y)?, &ks.keys, ks.text.as_deref().unwrap_or(""), color, opt)
            }
            Element::Captions(cp) => self.captions(cp)?,
            Element::Icon(ic) => {
                let opt = self.anim(o(), &ic.tin, ic.anim, &ic.dur, &ic.out)?;
                let kind = match ic.kind {
                    IconKind::Check => HIcon::Check,
                    IconKind::Cross => HIcon::Cross,
                    IconKind::Warn => HIcon::Warn,
                };
                let s = self.on("size", &ic.size)?.unwrap_or(48.0);
                h::icon(kind, self.n("x", &ic.x)?, self.n("y", &ic.y)?, s, opt)
            }
            Element::Image(im) => self.image(im)?,
            Element::Number(nm) => {
                let mut opt = o();
                if let Some(v) = self.on("size", &nm.size)? {
                    opt = opt.s(v);
                }
                if let Some(c) = self.oc("color", &nm.color)? {
                    opt = opt.color(c);
                }
                let opt = self.anim(opt, &nm.tin, nm.anim, &nm.dur, &nm.out)?;
                let n = self.n("n", &nm.n)?;
                let label = if n.fract() == 0.0 { format!("{}", n as i64) } else { format!("{n}") };
                h::num(self.n("x", &nm.x)?, self.n("y", &nm.y)?, label, opt)
            }
            Element::Arrow(a) => {
                let pts: Vec<[f32; 2]> = match (&a.points, &a.from, &a.to) {
                    (Some(p), None, None) => p.iter().map(|p| self.pt("points", p)).collect::<R<_>>()?,
                    (None, Some(f), Some(t)) => vec![self.pt("from", f)?, self.pt("to", t)?],
                    _ => return Err("give either `from` and `to`, or `points`".into()),
                };
                if pts.len() < 2 {
                    return Err("an arrow needs at least 2 points".into());
                }
                h::arrow_pts(&pts, self.stroke_opts(&a.color, &a.width, &a.tin, &a.dur)?)
            }
            Element::Line(l) => {
                let pts: Vec<[f32; 2]> = l.points.iter().map(|p| self.pt("points", p)).collect::<R<_>>()?;
                if pts.len() < 2 {
                    return Err("a line needs at least 2 points".into());
                }
                h::line_p(&pts, self.stroke_opts(&l.color, &l.width, &l.tin, &l.dur)?)
            }
            Element::Strike(s) => {
                let opt = self.grow_opts(&s.tin, &s.dur)?;
                h::strike(self.n("x", &s.x)?, self.n("y", &s.y)?, self.n("w", &s.w)?, self.c("color", &s.color)?, opt)
            }
            Element::Bar(b) => {
                let opt = self.grow_opts(&b.tin, &b.dur)?;
                h::bar(self.n("x", &b.x)?, self.n("y", &b.y)?, self.n("w", &b.w)?, self.n("h", &b.h)?, self.c("color", &b.color)?, opt)
            }
            Element::Box(bx) => {
                let mut opt = o();
                if let Some(c) = self.oc("bg", &bx.bg)? {
                    opt = opt.bg(c);
                }
                opt = self.edge(opt, &bx.border, &bx.radius)?;
                if bx.dashed == Some(true) {
                    opt = opt.dashed();
                }
                let opt = self.shadows(opt, &bx.shadows)?;
                let opt = self.anim(opt, &bx.tin, bx.anim, &bx.dur, &bx.out)?;
                h::div(self.n("x", &bx.x)?, self.n("y", &bx.y)?, self.n("w", &bx.w)?, self.n("h", &bx.h)?, opt)
            }
            Element::Window(wd) => {
                let opt = self.anim(o(), &wd.tin, wd.anim, &wd.dur, &wd.out)?;
                h::window_card(self.n("x", &wd.x)?, self.n("y", &wd.y)?, self.n("w", &wd.w)?, self.n("h", &wd.h)?, &wd.title, opt)
            }
            Element::Spinner(sp) => {
                let opt = self.anim(o(), &sp.tin, Some(sp.anim.unwrap_or(AnimName::Spin)), &sp.dur, &sp.out)?;
                h::spinner(self.n("x", &sp.x)?, self.n("y", &sp.y)?, self.on("size", &sp.size)?.unwrap_or(120.0), opt)
            }
        })
    }

    fn edge(&self, mut opt: O, border: &Option<BorderDef>, radius: &Option<Num>) -> R<O> {
        if let Some(b) = border {
            opt = opt.border(self.n("border.width", &b.width)?, self.c("border.color", &b.color)?);
        }
        if let Some(v) = self.on("radius", radius)? {
            opt = opt.radius(v);
        }
        Ok(opt)
    }

    fn shadows(&self, mut opt: O, shadows: &Option<Vec<ShadowDef>>) -> R<O> {
        for s in shadows.iter().flatten() {
            let z = |f: &str, v: &Option<Num>| self.on(f, v).map(|v| v.unwrap_or(0.0));
            opt = opt.shadow(z("shadows.x", &s.x)?, z("shadows.y", &s.y)?, z("shadows.blur", &s.blur)?, z("shadows.spread", &s.spread)?, self.c("shadows.color", &s.color)?);
        }
        Ok(opt)
    }

    /// Opens the picture, and works out which part of it goes where.
    fn image(&self, im: &Image) -> R<Els> {
        let path = self.dir.join(&im.file);
        self.files.borrow_mut().push(path.clone());
        let pic = Picture::open(&path).map_err(|e| format!("field file: {e}"))?;
        let (pw, ph) = pic.size;
        let part = match im.crop.as_deref() {
            None => paint::R::new(0.0, 0.0, pw, ph),
            Some([x, y, w, h]) => {
                let c = paint::R::new(self.n("crop", x)?, self.n("crop", y)?, self.n("crop", w)?, self.n("crop", h)?);
                if c.w <= 0.0 || c.h <= 0.0 || c.x < 0.0 || c.y < 0.0 || c.right() > pw || c.bottom() > ph {
                    return Err(format!("field crop: [{}, {}, {}, {}] is not inside the picture, which is {pw}x{ph}", c.x, c.y, c.w, c.h));
                }
                c
            }
            Some(c) => return Err(format!("field crop: give [x, y, w, h] (4 numbers), got {}", c.len())),
        };
        let (x, y, w, h) = (self.n("x", &im.x)?, self.n("y", &im.y)?, self.on("w", &im.w)?, self.on("h", &im.h)?);
        // in a box of `w` x `h`, one px of the scene is this many pixels of the picture
        let (part, r) = match (w, h) {
            (None, None) => return Err("give `w`, `h` or both: how large the picture is shown".into()),
            (Some(w), None) => (part, paint::R::new(x, y, w, w * part.h / part.w)),
            (None, Some(h)) => (part, paint::R::new(x, y, h * part.w / part.h, h)),
            (Some(w), Some(h)) if im.fit == Some(Fit::Cover) => {
                let k = (part.w / w).min(part.h / h);
                let seen = (w * k, h * k);
                (paint::R::new(part.x + (part.w - seen.0) / 2.0, part.y + (part.h - seen.1) / 2.0, seen.0, seen.1), paint::R::new(x, y, w, h))
            }
            (Some(w), Some(h)) => {
                let k = (part.w / w).max(part.h / h);
                let shown = (part.w / k, part.h / k);
                (part, paint::R::new(x + (w - shown.0) / 2.0, y + (h - shown.1) / 2.0, shown.0, shown.1))
            }
        };
        if im.fit.is_some() && (w.is_none() || h.is_none()) {
            return Err("field fit: it needs both `w` and `h`".into());
        }
        let border = im.border.as_ref().map_or(Ok(0.0), |b| self.n("border.width", &b.width))?;
        let canvas = crate::theme::canvas();
        if !(r.w > 2.0 * border && r.h > 2.0 * border && r.w <= 4.0 * canvas.0 && r.h <= 4.0 * canvas.1) {
            return Err(format!("the picture would be {}x{} px large; to show a part of it larger, use `crop`", r.w.round(), r.h.round()));
        }
        let opt = self.shadows(self.edge(o(), &im.border, &im.radius)?, &im.shadows)?;
        let opt = self.anim(opt, &im.tin, im.anim, &im.dur, &im.out)?;
        Ok(h::image(Arc::new(pic), part, r, im.pixels == Some(true), opt))
    }

    /// Reads the words of `captions`.
    fn captions(&self, cp: &Captions) -> R<Els> {
        let path = self.dir.join(&cp.file);
        self.files.borrow_mut().push(path.clone());
        let src = std::fs::read_to_string(&path).map_err(|e| e.to_string());
        let words = src.and_then(|s| captions::parse(&s)).map_err(|e| format!("field file: {}: {e}", path.display()))?;
        let max = self.on("words", &cp.words)?.unwrap_or(captions::WORDS as f32);
        if max < 1.0 {
            return Err(format!("field words: {max} is too few, give 1 or more"));
        }
        let all = crate::theme::canvas().0;
        let w = self.on("w", &cp.w)?.unwrap_or((all * 0.76).round());
        Ok(captions::captions(&captions::Captions {
            words,
            x: ((all - w) / 2.0).round(),
            y: self.n("y", &cp.y)?,
            w,
            size: self.on("size", &cp.size)?.unwrap_or(captions::SIZE),
            color: self.oc("color", &cp.color)?.unwrap_or(crate::theme::theme().g),
            max: max as usize,
        }))
    }

    /// Reads the file of a `code` element, and finds the lines it talks about.
    fn code(&self, cd: &Code) -> R<code::Code> {
        let (src, name) = match (&cd.file, &cd.text) {
            (Some(f), None) => {
                let path = self.dir.join(f);
                self.files.borrow_mut().push(path.clone());
                let src = std::fs::read_to_string(&path).map_err(|e| format!("field file: {}: {e}", path.display()))?;
                (src, path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
            }
            (None, Some(t)) => (t.clone(), String::new()),
            _ => return Err("give either `file` or `text`".into()),
        };
        let lang = match &cd.lang {
            None => Lang::of_file(Path::new(&name), &src),
            Some(l) => Lang::named(l).ok_or_else(|| {
                let names = Lang::names();
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                let hint = super::suggest(l, &names).map(|s| format!(" (did you mean `{s}`?)")).unwrap_or_default();
                format!("field lang: unknown language {l:?}{hint}; use a name or a file ending, e.g. rust, sh, yaml, conf")
            })?,
        };
        let theme = cd.theme.or(self.code_theme).unwrap_or(CodeTheme::TokyonightNight);
        let src: Vec<&str> = src.trim_end().lines().map(str::trim_end).collect();
        let last = src.len();
        let (first, end) = match &cd.lines {
            None => (1, last),
            Some(Lines(l)) if l.len() == 1 && l[0].1 <= last => l[0],
            Some(Lines(l)) if l.len() == 1 => return Err(format!("field lines: the file has only {last} lines")),
            Some(_) => return Err("field lines: one range, e.g. \"5-20\"".into()),
        };
        if last == 0 {
            return Err("there is no code to show: the file is empty".into());
        }
        // where `lines` or `find` points to, counted from the first line that is shown
        let place = |field: &str, lines: &Option<Lines>, find: &Option<String>| -> R<Vec<(usize, usize)>> {
            let found = match (lines, find) {
                (Some(Lines(l)), None) => l.clone(),
                (None, Some(text)) => {
                    let hits: Vec<usize> = (first..=end).filter(|n| src[n - 1].contains(text.as_str())).collect();
                    match hits[..] {
                        [n] => vec![(n, n)],
                        [] => return Err(format!("field {field}: no line has {text:?} in it")),
                        _ => return Err(format!("field {field}: {text:?} is in lines {}; write more of the line, or use `lines`", hits.iter().map(usize::to_string).collect::<Vec<_>>().join(", "))),
                    }
                }
                (None, None) => vec![(first, end)],
                _ => return Err(format!("field {field}: give either `lines` or `find`")),
            };
            match found.iter().find(|(a, b)| *a < first || *b > end) {
                Some((a, b)) => Err(format!("field {field}: line {} is not shown (only {first} to {end})", if *a < first { a } else { b })),
                None => Ok(found.iter().map(|(a, b)| (a - first, b - first)).collect()),
            }
        };
        let (mut typed, mut marks) = (vec![], vec![]);
        for t in &cd.typed {
            let (at, dur) = (self.n("type.at", &t.at)?, self.on("type.dur", &t.dur)?);
            for (i, lines) in place("type", &t.lines, &t.find)?.into_iter().enumerate() {
                if i > 0 {
                    return Err("field type: one range for each entry, e.g. [{ lines: 3, at: 1 }, { lines: 7, at: 4 }]".into());
                }
                if let Some(twice) = typed.iter().find(|o: &&code::Typed| o.lines.0 <= lines.1 && lines.0 <= o.lines.1) {
                    return Err(format!("field type: line {} is typed twice", first + twice.lines.0.max(lines.0)));
                }
                typed.push(code::Typed { lines, at, dur, by_line: t.by == Some(TypeBy::Line) });
            }
        }
        for m in &cd.mark {
            if m.lines.is_none() && m.find.is_none() {
                return Err("field mark: say which lines, with `lines` or `find`".into());
            }
            let color = self.oc("mark.color", &m.color)?.unwrap_or(crate::theme::theme().g);
            marks.push(code::Mark { lines: place("mark", &m.lines, &m.find)?, at: self.n("mark.at", &m.at)?, until: self.on("mark.until", &m.until)?, color });
        }
        Ok(code::Code {
            x: self.n("x", &cd.x)?,
            y: self.n("y", &cd.y)?,
            w: self.n("w", &cd.w)?,
            h: self.on("h", &cd.h)?,
            title: cd.title.clone().unwrap_or(name),
            lines: syntax::highlight(&src.join("\n"), lang, theme)[first - 1..end].iter().map(|l| expand_tabs(l)).collect(),
            colors: {
                let (bg, text) = syntax::window(theme);
                WindowColors::from(bg, text)
            },
            first,
            size: self.on("size", &cd.size)?,
            typed,
            marks,
        })
    }

    fn stroke_opts(&self, color: &Option<String>, width: &Option<Num>, tin: &Option<Num>, dur: &Option<Num>) -> R<O> {
        let mut opt = o();
        if let Some(c) = self.oc("color", color)? {
            opt = opt.color(c);
        }
        if let Some(v) = self.on("width", width)? {
            opt = opt.width(v);
        }
        if let Some(v) = self.on("in", tin)? {
            opt = opt.at(v);
        }
        if let Some(v) = self.on("dur", dur)? {
            opt = opt.dur(v);
        }
        Ok(opt)
    }

    fn grow_opts(&self, tin: &Option<Num>, dur: &Option<Num>) -> R<O> {
        let mut opt = o();
        if let Some(v) = self.on("in", tin)? {
            opt = opt.at(v);
        }
        if let Some(v) = self.on("dur", dur)? {
            opt = opt.dur(v);
        }
        Ok(opt)
    }
}

/// Tabs as spaces, to the next 4th place.
fn expand_tabs(line: &[(char, Rgba)]) -> Vec<(char, Rgba)> {
    let mut out = vec![];
    for (c, color) in line {
        let places = if *c == '\t' { 4 - out.len() % 4 } else { 1 };
        out.extend(std::iter::repeat_n((if *c == '\t' { ' ' } else { *c }, *color), places));
    }
    out
}

fn weight(v: f32) -> R<u16> {
    if (100.0..=1000.0).contains(&v) && v.fract() == 0.0 { Ok(v as u16) } else { Err(format!("field weight: {v} is not a font weight (100–1000)")) }
}

fn custom_fonts(def: Option<&FontsDef>, dir: &Path) -> R<crate::fonts::Custom> {
    use crate::fonts::CustomFamily;
    let fam = |f: &Option<FontFamilyDef>, which: &str| -> R<Option<CustomFamily>> {
        let path = |p: &str| -> R<std::path::PathBuf> {
            let full = dir.join(p);
            if full.is_file() { Ok(full) } else { Err(format!("fonts.{which}: font file {} not found", full.display())) }
        };
        Ok(match f {
            None => None,
            Some(FontFamilyDef::Variable(p)) => Some(CustomFamily::Variable(path(p)?)),
            Some(FontFamilyDef::Weights(m)) => {
                if m.is_empty() {
                    return Err(format!("fonts.{which}: give at least one weight: file"));
                }
                Some(CustomFamily::Weights(m.iter().map(|(w, p)| Ok((w.0, path(p)?))).collect::<R<_>>()?))
            }
        })
    };
    let Some(d) = def else { return Ok(Default::default()) };
    Ok(crate::fonts::Custom { sans: fam(&d.sans, "sans")?, mono: fam(&d.mono, "mono")? })
}

fn background(def: Option<&BackgroundDef>, pal: &Palette, vars: &indexmap::IndexMap<String, Num>, w: u32, h: u32) -> R<BgOpts> {
    let mut o = BgOpts::default();
    let Some(d) = def else { return Ok(o) };
    let env = Env::new(vars, None, w as f64, h as f64);
    let rgb = |c: Rgba| [c.r as f32, c.g as f32, c.b as f32];
    let color = |field: &str, s: &str| pal.parse(s).map_err(|e| format!("background.{field}: {e}"));
    let num = |field: &str, n: &Num| env.eval(n).map(|v| v as f32).map_err(|e| format!("background.{field}: {e}"));
    if let Some(b) = &d.base {
        o.base = match b {
            BaseDef::Named(s) if s == "default" => Base::Gradient(crate::background::default_stops()),
            BaseDef::Named(s) if s == "none" || s == "transparent" => Base::None,
            BaseDef::Named(s) => Base::Solid(rgb(color("base", s)?)),
            BaseDef::Stops(v) => {
                if v.len() < 2 {
                    return Err("background.base: a gradient needs at least 2 colors".into());
                }
                let cols: Vec<[f32; 3]> = v.iter().map(|s| color("base", s).map(rgb)).collect::<R<_>>()?;
                // 3 colors use the default stop positions (0, 48%, 100%), others are spread evenly
                let n = cols.len();
                let pos = |i: usize| if n == 3 { [0.0, 0.48, 1.0][i] } else { i as f32 / (n - 1) as f32 };
                Base::Gradient(cols.into_iter().enumerate().map(|(i, c)| (pos(i), c)).collect())
            }
        };
    }
    let g = crate::theme::theme().g;
    match &d.grid {
        None => {}
        Some(Toggle::On(false)) => o.grid = None,
        Some(Toggle::On(true)) => {}
        Some(Toggle::With(gd)) => {
            let c = gd.color.as_deref().map(|s| color("grid.color", s)).transpose()?.unwrap_or(g);
            let a = gd.opacity.as_ref().map(|n| num("grid.opacity", n)).transpose()?.unwrap_or(0.06);
            o.grid = Some((c, a.clamp(0.0, 1.0)));
        }
    }
    match &d.glow {
        None => {}
        Some(Toggle::On(false)) => o.glow = None,
        Some(Toggle::On(true)) => {}
        Some(Toggle::With(gd)) => {
            let c = gd.color.as_deref().map(|s| color("glow.color", s)).transpose()?.unwrap_or(g);
            let a = gd.opacity.as_ref().map(|n| num("glow.opacity", n)).transpose()?.unwrap_or(0.12);
            o.glow = Some((c, a.clamp(0.0, 1.0)));
        }
    }
    Ok(o)
}

#[cfg(test)]
mod tests {
    use crate::paint::R;
    use crate::scene::{Content, Prim};
    use std::path::Path;

    /// The logo (2790 x 2541 px) with these fields: (part of the picture, place in the scene).
    fn logo(fields: &str) -> Result<(R, R), String> {
        crate::fonts::init().unwrap();
        let src = format!("scenes: [{{ name: s, dur: 2, elements: [{{ image: {{ file: assets/codeops-logo.png, x: 100, y: 200, {fields} }} }}] }}]");
        let l = super::build(crate::scenefile::parse(Path::new("t.yaml"), &src).unwrap(), Path::new("."))?;
        assert_eq!(l.files, [Path::new("./assets/codeops-logo.png")]); // `motion watch` follows it
        let Content::Prims(p) = &l.scenes[0].els.0[0].content else { panic!() };
        Ok(p.iter().find_map(|p| if let Prim::Image { part, rect, .. } = p { Some((*part, *rect)) } else { None }).unwrap())
    }

    #[test]
    fn a_picture_is_never_stretched() {
        let all = R::new(0.0, 0.0, 2790.0, 2541.0);
        let same = |got: (R, R), part: R, rect: R| {
            let near = |a: R, b: R| [a.x - b.x, a.y - b.y, a.w - b.w, a.h - b.h].iter().all(|d| d.abs() < 0.01);
            assert!(near(got.0, part) && near(got.1, rect), "{got:?}, expected {part:?} {rect:?}");
        };
        same(logo("w: 465").unwrap(), all, R::new(100.0, 200.0, 465.0, 423.5));
        same(logo("h: 423.5").unwrap(), all, R::new(100.0, 200.0, 465.0, 423.5));
        same(logo("w: 665, h: 423.5").unwrap(), all, R::new(200.0, 200.0, 465.0, 423.5)); // in the middle
        same(logo("w: 400, h: 200, fit: cover").unwrap(), R::new(0.0, 573.0, 2790.0, 1395.0), R::new(100.0, 200.0, 400.0, 200.0));
        same(logo("w: 300, crop: [30, 40, 100, 50]").unwrap(), R::new(30.0, 40.0, 100.0, 50.0), R::new(100.0, 200.0, 300.0, 150.0));
        // the picture ends under the middle of the border
        same(logo("w: 200, crop: [0, 0, 400, 400], border: { width: 10, color: g }").unwrap(), R::new(10.0, 10.0, 380.0, 380.0), R::new(105.0, 205.0, 190.0, 190.0));
    }

    #[test]
    fn says_what_is_wrong_with_an_image() {
        for (fields, words) in [
            ("in: 1", "give `w`, `h` or both"),
            ("w: 100, fit: cover", "field fit: it needs both `w` and `h`"),
            ("w: 100, crop: [0, 0, 100]", "field crop: give [x, y, w, h] (4 numbers), got 3"),
            ("w: 100, crop: [2700, 0, 100, 100]", "field crop: [2700, 0, 100, 100] is not inside the picture, which is 2790x2541"),
            ("w: 100000", "the picture would be 100000x91075 px large; to show a part of it larger, use `crop`"),
            ("w: 0", "the picture would be 0x0 px large"),
        ] {
            let e = logo(fields).unwrap_err();
            assert!(e.contains(words) && e.contains("scene \"s\", element 1 (image): "), "{fields}: {e}");
        }
    }
}
