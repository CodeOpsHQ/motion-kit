// SPDX-License-Identifier: MIT
//! `motion check`: text that is too long for its place. The layout never cuts a text, so one that is
//! too long runs out of the picture, out of its box or over the border, and only the picture shows it.
//! The elements are already built here, so this measures the real outlines of the letters.
//! For `image` it finds pictures that are too small, too high, or need a font that isn't there, and for
//! `captions` words that come too late or are covered by the buttons of an app.
use super::model::Element;
use crate::paint::R;
use crate::scene::{Content, El, Prim, Track};

/// One element of a scene with what it was built into.
pub struct Placed<'a> {
    pub el: &'a Element,
    pub els: &'a [El],
}

/// Less than this (px) is rounding, not a problem.
const TOL: f32 = 1.0;
/// Closer than this (px) to the border of a box looks like touching it. (The tightest text that
/// looks right in the 440 scenes this was tried on has 5.9 px.)
const NEAR: f32 = 4.0;
/// A picture that is enlarged more than this looks soft.
const SOFT: f32 = 1.5;
/// On a phone, YouTube Shorts, TikTok and Reels put their buttons and texts on a vertical video: to the
/// right of and below this place (in a picture of 1080x1920).
const APP: (f32, f32) = (950.0, 1590.0);

/// Warnings for one scene, e.g. `scene "intro", element 3 (text "podman ps"): 40 px too wide for the picture`.
pub fn check(scene: &str, chapter: &[El], placed: &[Placed], canvas: (f32, f32), dur: f32) -> Vec<String> {
    let picture = R::new(0.0, 0.0, canvas.0, canvas.1);
    let mut out = vec![];
    // a chapter title that wraps lands on the green bar under it
    if let [_, _, title, bar, ..] = chapter
        && let Some(t) = ink(std::slice::from_ref(title))
        && t.bottom() > bar.bbox.y
    {
        out.push(format!("scene {scene:?}, chapter: the title needs more than one line and runs into the bar under it"));
    }
    for (i, p) in placed.iter().enumerate() {
        out.extend(image(p, picture).into_iter().chain(captions(p, picture, dur)).map(|what| format!("scene {scene:?}, element {} ({}{}): {what}", i + 1, p.el.kind(), said(p.el))));
        let Some(text) = ink(p.els) else { continue };
        let problem = over(text.union(own_width(p).unwrap_or(text)), picture, "of the picture")
            .or_else(|| in_box(text, own_box(p)?, "its box"))
            .or_else(|| over(text, given_width(p, text)?, "of its width `w`"))
            .or_else(|| in_box(text, box_behind(p, text, &placed[..i])?, "the box behind it"));
        let whose = format!("scene {scene:?}, element {} ({}{})", i + 1, p.el.kind(), said(p.el));
        if let Some(what) = problem {
            out.push(format!("{whose}: {} {what}", line(p, text).map_or("the text".into(), |n| format!("line {n}"))));
        }
        let end = p.els.iter().filter_map(|e| e.track.as_ref()).map(Track::end).fold(0.0, f32::max);
        if end > dur + 0.05 {
            out.push(format!("{whose}: the typing or a mark ends at {end:.1} s, after the end of the scene ({dur:.1} s)"));
        }
    }
    out
}

/// What is wrong with an `image`.
fn image(p: &Placed, picture: R) -> Vec<String> {
    let Element::Image(im) = p.el else { return vec![] };
    let Content::Prims(prims) = &p.els[0].content else { return vec![] };
    let Some((pic, part, rect)) = prims.iter().find_map(|p| if let Prim::Image { pic, part, rect, .. } = p { Some((pic, part, rect)) } else { None }) else { return vec![] };
    let mut out = vec![];
    // with both `w` and `h` someone chose the size; with one of them the other is a surprise
    if im.w.is_none() || im.h.is_none() {
        out.extend(over(p.els[0].bbox, picture, "of the scene").map(|what| format!("the picture {what}")));
    }
    let scale = crate::text::scale();
    let larger = rect.w * scale / part.w;
    if larger > SOFT && !pic.is_svg() && im.pixels != Some(true) {
        let at = if scale > 1.0 { " in 4K" } else { "" };
        let all = p.els[0].bbox; // `part` is a bit smaller: without what is under the border
        let (w, h) = (part.w * all.w / rect.w, part.h * all.h / rect.h);
        out.push(format!("looks soft{at}: {w:.0}x{h:.0} pixels are shown {larger:.1} times larger; use a larger picture, or make it at most {:.0} px wide", (all.w * SOFT / larger).floor()));
    }
    for font in &pic.missing_fonts {
        out.push(format!("its text needs the font {font:?}, which is not installed here, so another one is drawn; install it, or save the picture with the text as paths"));
    }
    out
}

/// What is wrong with `captions`.
fn captions(p: &Placed, picture: R, dur: f32) -> Vec<String> {
    if !matches!(p.el, Element::Captions(_)) {
        return vec![];
    }
    let mut out = vec![];
    let starts = || p.els.iter().filter_map(|e| e.track.as_ref()?.show.map(|s| s.0));
    if let Some(wide) = p.els.iter().find(|e| ink(std::slice::from_ref(e)).is_some_and(|i| i.w > e.bbox.w + TOL)) {
        let at = wide.track.as_ref().and_then(|t| t.show).map_or(0.0, |s| s.0);
        out.push(format!("at {at:.1} s a word is wider than `w` ({:.0} px)", wide.bbox.w));
    }
    let late = starts().filter(|s| *s >= dur).count();
    if late > 0 {
        out.push(format!("{late} of {} words come after the end of the scene ({dur:.1} s), the last one at {:.1} s", p.els.len(), starts().fold(0.0, f32::max)));
    }
    if let Some(text) = ink(p.els).filter(|_| picture.w / picture.h < 0.6) {
        let (right, bottom) = ((APP.0 / 1080.0 * picture.w).round(), (APP.1 / 1920.0 * picture.h).round());
        let side = if text.bottom() > bottom { Some(format!("below y {bottom}")) } else { (text.right() > right).then(|| format!("to the right of x {right}")) };
        if let Some(side) = side {
            out.push(format!("phone apps (Shorts, TikTok, Reels) cover a part of it with their buttons and texts: keep captions out of the place {side}"));
        }
    }
    out
}

/// The side where `a` has the least space inside `b` (negative: it sticks out), with its name.
fn tightest(a: R, b: R) -> (f32, &'static str) {
    let sides = [(b.right() - a.right(), "on the right"), (a.x - b.x, "on the left"), (b.bottom() - a.bottom(), "at the bottom"), (a.y - b.y, "at the top")];
    sides.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap()
}

fn over(a: R, b: R, what: &str) -> Option<String> {
    let (space, side) = tightest(a, b);
    (space < -TOL).then(|| format!("runs {} px out {what} {side}", (-space).ceil()))
}

fn in_box(a: R, b: R, what: &str) -> Option<String> {
    let (space, side) = tightest(a, b);
    over(a, b, &format!("of {what}")).or_else(|| (space < NEAR).then(|| format!("touches the border of {what} {side}")))
}

/// The box around the visible letters.
fn ink(els: &[El]) -> Option<R> {
    let prims = els.iter().flat_map(|e| match &e.content {
        Content::Prims(p) => p.as_slice(),
        Content::Variants(v) => v.last().map_or(&[][..], |p| p),
        Content::Line { .. } => &[],
    });
    let mut b: Option<R> = None;
    for p in prims {
        let Prim::Glyphs { fills, stroke, .. } = p else { continue };
        for (path, _) in fills.iter().filter(|f| f.1.visible() || stroke.is_some()) {
            let r = R::from_sk(path.bounds());
            b = Some(b.map_or(r, |b| b.union(r)));
        }
    }
    b
}

/// The line of `code` that reaches the furthest to the right.
fn line(p: &Placed, text: R) -> Option<usize> {
    p.els.iter().filter(|e| e.track.as_ref().is_some_and(|t| t.line > 0) && ink(std::slice::from_ref(e)).is_some_and(|r| r.right() >= text.right() - 0.5)).find_map(|e| e.track.as_ref().map(|t| t.line))
}

/// An element whose box is as big as its text: the whole box has to fit in the picture.
fn own_width(p: &Placed) -> Option<R> {
    let auto = matches!(p.el, Element::Keys(_) | Element::Code(_)) || matches!(p.el, Element::Chip(c) if c.w.is_none());
    auto.then(|| p.els[0].bbox)
}

/// The element's own box.
fn own_box(p: &Placed) -> Option<R> {
    let own = matches!(p.el, Element::Node(_) | Element::Codebox(_) | Element::Code(_) | Element::Window(_) | Element::Number(_) | Element::Chip(_));
    own.then(|| inside(p.els))
}

/// The inside of a box: without its border.
fn inside(els: &[El]) -> R {
    let border = match &els[0].content {
        Content::Prims(p) => if let Some(Prim::Box { border: Some((w, _)), .. }) = p.first() { *w } else { 0.0 },
        _ => 0.0,
    };
    els[0].bbox.inflate(-border)
}

/// The `w` of a text. Only the sides count: a text has no height of its own.
fn given_width(p: &Placed, text: R) -> Option<R> {
    let has_w = matches!(p.el, Element::Text(t) if t.w.is_some()) || matches!(p.el, Element::Title(t) if t.w.is_some());
    has_w.then(|| R::new(p.els[0].bbox.x, text.y, p.els[0].bbox.w, text.h))
}

/// The smallest box, card or window drawn earlier that a text was put on (its first letters are inside).
fn box_behind(p: &Placed, text: R, earlier: &[Placed]) -> Option<R> {
    if !matches!(p.el, Element::Text(_) | Element::Title(_)) {
        return None;
    }
    let (x, y) = (text.x + text.h.min(text.w) / 2.0, text.y + text.h / 2.0);
    earlier
        .iter()
        .filter(|e| matches!(e.el, Element::Box(_) | Element::Card(_) | Element::Window(_) | Element::Node(_)) && together(e.els, p.els))
        .map(|e| inside(e.els))
        .filter(|b| b.x < x && x < b.right() && b.y < y && y < b.bottom())
        .min_by(|a, b| (a.w * a.h).total_cmp(&(b.w * b.h)))
}

/// Both are on the screen at some moment.
fn together(a: &[El], b: &[El]) -> bool {
    let span = |e: &[El]| e[0].anim.map_or((0.0, f32::INFINITY), |a| (a.tin, a.out.unwrap_or(f32::INFINITY)));
    let ((a0, a1), (b0, b1)) = (span(a), span(b));
    a0 < b1 && b0 < a1
}

/// The start of the text, to find the element in the file.
fn said(el: &Element) -> String {
    let text = match el {
        Element::Text(e) => &e.text,
        Element::Label(s) => s,
        Element::Title(e) => &e.text,
        Element::Node(e) => &e.title,
        Element::Chip(e) => &e.text,
        Element::Codebox(e) => &e.text,
        Element::Code(e) => e.file.as_ref().or(e.title.as_ref()).or(e.text.as_ref()).unwrap(),
        Element::Window(e) => &e.title,
        Element::Keys(e) => &e.keys.join(" "),
        Element::Image(e) => &e.file,
        Element::Captions(e) => &e.file,
        _ => return String::new(),
    };
    let plain = crate::text::plain(text);
    let short: String = plain.chars().take(30).collect();
    format!(" \"{}{}\"", short.trim_end(), if short.len() < plain.len() { "…" } else { "" })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    /// The warnings for one scene with these elements (YAML flow maps, one per line).
    fn warnings(elements: &[&str]) -> Vec<String> {
        crate::fonts::init().unwrap();
        let list: String = elements.iter().map(|e| format!("      - {e}\n")).collect();
        let src = format!("scenes:\n  - name: s\n    dur: 3\n    elements:\n{list}");
        let file = crate::scenefile::parse(Path::new("t.yaml"), &src).unwrap();
        crate::scenefile::build::build(file, Path::new(".")).unwrap().warnings
    }

    /// Exactly one warning, with these words in it.
    fn one(elements: &[&str], words: &[&str]) {
        let w = warnings(elements);
        assert!(w.len() == 1 && words.iter().all(|x| w[0].contains(x)), "{words:?} expected, got {w:?}");
    }

    const LONG: &str = "a command that is much too long for the place it was put in";

    #[test]
    fn finds_text_that_is_too_long() {
        one(&[&format!("text: {{ x: 1200, y: 100, text: {LONG}, nowrap: true }}")], &["scene \"s\", element 1 (text \"a command that is much too lon…\")", "out of the picture on the right"]);
        one(&[&format!("codebox: {{ x: 100, y: 100, w: 600, h: 100, text: {LONG} }}")], &["(codebox", "out of its box on the right"]);
        one(&["node: { x: 100, y: 100, w: 200, h: 120, title: averyveryverylongname }"], &["(node", "its box"]);
        one(&[&format!("node: {{ x: 100, y: 100, w: 400, h: 120, title: short, sub: {LONG} {LONG} }}")], &["(node", "its box at the"]);
        one(&[&format!("code: {{ x: 100, y: 100, w: 600, size: 30, title: t, text: 'a = 1\n\n\n      b = {LONG}' }}")], &["(code \"t\"): line 3 runs", "its box on the right"]);
        one(&["code: { x: 100, y: 900, w: 600, size: 40, title: t, text: 'a\n\n\n      b\n\n\n      c' }"], &["(code", "the picture at the bottom"]);
        one(&["code: { x: 100, y: 100, w: 600, title: t, text: some letters, type: [{ at: 2.8 }] }"], &["the typing or a mark ends at 3.2 s, after the end of the scene (3.0 s)"]);
        one(&["window: { x: 100, y: 100, w: 300, h: 200, title: a_long_file_name.container }"], &["(window", "its box on the right"]);
        one(&["chip: { x: 1750, y: 100, h: 60, text: too wide }"], &["(chip", "the picture on the right"]);
        one(&["chip: { x: 1700, y: 100, h: 60, text: too far right }"], &["(chip", "its box at the"]); // it wraps
        one(&["chip: { x: 100, y: 100, h: 60, w: 100, text: too narrow }"], &["(chip", "its box"]);
        one(&["keys: { x: 1500, y: 800, keys: [Ctrl, B], text: my prefix }"], &["(keys \"Ctrl B\")", "the picture on the right"]);
        one(&[&format!("text: {{ x: 0, y: 100, w: 400, center: true, nowrap: true, text: {LONG} }}")], &["its width `w` on the right"]);
    }

    #[test]
    fn finds_text_on_a_box_that_is_too_small() {
        let note = |w: u32| format!("box: {{ x: 600, y: 800, w: {w}, h: 108, border: {{ width: 3, color: g }} }}");
        let text = "text: { x: 630, y: 826, text: every window, nowrap: true }";
        assert_eq!(warnings(&[&note(400), text]), [""; 0]);
        one(&[&note(300), text], &["element 2", "out of the box behind it on the right"]);
        // the text ends 358 px after the left edge of the box: inside, but on the border
        let w = (300..420).filter(|w| warnings(&[&note(*w), text]).iter().any(|m| m.contains("touches the border of the box behind it on the right"))).count();
        assert!((4..=6).contains(&w), "{w}");
        // a box that is gone before the text comes is not behind it
        let gone = note(300).replace("h: 108", "h: 108, in: 0, out: 1");
        assert_eq!(warnings(&[&gone, &text.replace("nowrap: true", "nowrap: true, in: 1.5")]), [""; 0]);
    }

    #[test]
    fn finds_pictures_that_do_not_fit() {
        let logo = |fields: &str| format!("image: {{ file: assets/codeops-logo.png, {fields} }}"); // 2790 x 2541
        assert_eq!(warnings(&[&logo("x: 100, y: 100, w: 600, crop: [0, 0, 400, 100]")]), [""; 0]);
        one(&[&logo("x: 100, y: 100, w: 800, crop: [0, 0, 400, 100]")], &["element 1 (image \"assets/codeops-logo.png\"): looks soft: 400x100 pixels are shown 2.0 times larger", "at most 600 px"]);
        one(&[&logo("x: 100, y: 500, w: 690")], &["the picture runs 49 px out of the scene at the bottom"]);
        assert_eq!(warnings(&[&logo("x: -100, y: 500, w: 690, h: 690, fit: cover")]), [""; 0]); // both given: meant like that
        assert_eq!(warnings(&[&logo("x: 100, y: 100, w: 900, crop: [0, 0, 20, 10], pixels: true")]), [""; 0]);
    }

    #[test]
    fn finds_captions_that_are_not_seen() {
        crate::fonts::init().unwrap();
        // the last word of the example starts at 4.98 s
        let warnings = |size: &str, dur: f32, fields: &str| {
            let src = format!("size: {size}\nscenes: [{{ name: s, dur: {dur}, elements: [{{ captions: {{ file: examples/files/words.json, {fields} }} }}] }}]");
            crate::scenefile::build::build(crate::scenefile::parse(Path::new("t.yaml"), &src).unwrap(), Path::new(".")).unwrap().warnings
        };
        let (phone, wide) = ("1080x1920", "1920x1080");
        assert_eq!(warnings(phone, 8.0, "y: 1300"), [""; 0]);
        assert_eq!(warnings(wide, 8.0, "y: 900, size: 60"), [""; 0]);
        for (size, dur, fields, want) in [
            (phone, 8.0, "y: 1570", "keep captions out of the place below y 1590"),
            (phone, 8.0, "y: 1300, w: 1060, size: 100", "to the right of x 950"),
            ("2160x3840", 8.0, "y: 3170", "below y 3180"),
            (phone, 8.0, "y: 1300, w: 100", "a word is wider than `w` (100 px)"),
            (phone, 3.0, "y: 1300", "after the end of the scene (3.0 s), the last one at "),
            (wide, 8.0, "y: 1060", "out of the picture at the bottom"),
        ] {
            let w = warnings(size, dur, fields);
            assert!(w.len() == 1 && w[0].contains(want) && w[0].contains("(captions \"examples/files/words.json\")"), "{want:?} expected, got {w:?}");
        }
    }

    #[test]
    fn a_chapter_title_has_one_line() {
        let card = |title: &str| {
            crate::fonts::init().unwrap();
            let file = crate::scenefile::parse(Path::new("t.yaml"), &format!("scenes: [{{ name: c, chapter: {{ n: 1, title: {title}, sub: text }} }}]")).unwrap();
            crate::scenefile::build::build(file, Path::new(".")).unwrap().warnings
        };
        assert_eq!(card("Daemonless"), [""; 0]);
        assert!(card(LONG)[0].contains("more than one line"));
    }

    #[test]
    fn our_own_files_have_no_warnings() {
        crate::fonts::init().unwrap();
        for f in ["scenes/podman.yaml", "scenes/kit.yaml", "examples/hello.yaml", "examples/demo.yaml", "examples/keys.yaml", "examples/code.yaml", "examples/image.yaml", "examples/captions.yaml"] {
            assert_eq!(crate::scenefile::load(Path::new(f)).unwrap().warnings, [""; 0], "{f}");
        }
    }
}
