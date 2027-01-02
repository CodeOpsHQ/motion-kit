// SPDX-License-Identifier: MIT
//! The `code` element: a window with the lines of a real file. Every line is a part of its own, so
//! lines can be typed, make room for new lines and get darker while another one is explained.
use crate::fonts::Family;
use crate::helpers::{FREE, O, boxp, plain, window_in};
use crate::paint::{R, Rgba};
use crate::scene::{Anim, AnimKind, El, Els, Track};
use crate::text::{Glyph, Item, Layout, TStyle, layout};
use crate::theme::{WindowColors, canvas, theme};
use std::collections::HashMap;

/// Title bar with its border, space over and under the lines, space left and right of them.
const BAR: f32 = 65.0;
const TOP: f32 = 22.0;
const BOTTOM: f32 = 26.0;
const SIDE: f32 = 48.0;
/// Letters per second, and the break at the end of a line (in letters).
const SPEED: f32 = 25.0;
const BREAK: f32 = 3.0;
/// How long the lines below need to move down. They start early, so the typing starts on time.
const ROOM: f32 = 0.25;
/// `by: line`: the time for one line, and from one line to the next.
const LINE: f32 = 0.25;
const NEXT_LINE: f32 = 0.08;
/// How much is left of the other lines while one is marked.
const DIM: f32 = 0.4;
/// Sizes the letters get when no `size` is given.
const SIZES: std::ops::RangeInclusive<u32> = 18..=40;

/// The lines from … to (both included), counted from 0 in `Code::lines`.
pub type Range = (usize, usize);

pub struct Typed {
    pub lines: Range,
    pub at: f32,
    pub dur: Option<f32>,
    pub by_line: bool,
}

pub struct Mark {
    pub lines: Vec<Range>,
    pub at: f32,
    pub until: Option<f32>,
    pub color: Rgba,
}

pub struct Code {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: Option<f32>,
    pub title: String,
    pub lines: Vec<Vec<(char, Rgba)>>,
    pub colors: WindowColors,
    /// The number of the first line in the file.
    pub first: usize,
    pub size: Option<f32>,
    pub typed: Vec<Typed>,
    pub marks: Vec<Mark>,
}

/// Letters on a fixed grid. Each is laid out on its own, so the font never joins `--` or `://` to
/// one sign, and the picture is the same at every scale.
struct Grid {
    st: TStyle,
    /// Width of one letter.
    cell: f32,
    cache: HashMap<char, (Layout, f32)>,
}

impl Grid {
    fn new(size: f32, line_h: f32) -> Grid {
        let mut st = TStyle::new(Family::Mono, 700, size, theme().w);
        st.lh = Some(line_h / size);
        // measured big, because small widths are rounded to whole pixels
        let big = TStyle { size: 1000.0, ..st };
        let cell = layout(&[Item::Text("0".into(), big)], &big, &FREE).w * size / 1000.0;
        Grid { st, cell, cache: HashMap::new() }
    }

    /// One line, and the right edge of every letter (from the left edge of the line).
    fn line(&mut self, chars: &[(char, Rgba)]) -> (Layout, Vec<f32>) {
        let mut out = Layout { glyphs: vec![], w: 0.0, h: 0.0 };
        let mut edges = vec![];
        for (ch, color) in chars {
            let (st, cell) = (self.st, self.cell);
            let (l, w) = self.cache.entry(*ch).or_insert_with(|| {
                let l = layout(&[Item::Text(ch.to_string(), st)], &st, &FREE);
                // letters of other fonts (wide ones, emoji) take as many places as they need
                let w = if *ch == ' ' { cell } else { (l.w / cell - 0.1).ceil().max(0.0) * cell };
                (l, w)
            });
            out.glyphs.extend(l.glyphs.iter().map(|g| Glyph { x: out.w + g.x, color: *color, ..*g }));
            out.w += *w;
            edges.push(out.w);
        }
        (out, edges)
    }
}

/// The size of the letters and the height of a line: as big as fits into the window.
fn fit(c: &Code) -> (f32, f32) {
    let (n, longest) = (c.lines.len().max(1) as f32, c.lines.iter().map(Vec::len).max().unwrap_or(0) as f32);
    let space = c.h.unwrap_or(canvas().1 - 50.0 - c.y) - BAR - TOP - BOTTOM;
    let fits = |size: f32| longest * size * 0.6 <= c.w - 2.0 * SIDE && n * (size * 1.2).ceil() <= space;
    let size = c.size.unwrap_or_else(|| SIZES.rev().map(|s| s as f32).find(|s| fits(*s)).unwrap_or(*SIZES.start() as f32));
    (size, (size * 1.5).round().min((space / n).floor()).max((size * 1.2).ceil()))
}

pub fn code(c: &Code, o: O) -> Els {
    let (size, line_h) = fit(c);
    let mut grid = Grid::new(size, line_h);
    let h = c.h.unwrap_or(BAR + TOP + BOTTOM + line_h * c.lines.len() as f32);
    let (left, top) = (c.x + SIDE, c.y + BAR + TOP);
    let line_y = |i: usize| top + i as f32 * line_h;

    // when every letter appears
    let (texts, edges): (Vec<Layout>, Vec<Vec<f32>>) = c.lines.iter().map(|l| grid.line(l)).unzip();
    let indent = |i: usize| c.lines[i].iter().take_while(|ch| ch.0 == ' ').count();
    let mut typed: Vec<Vec<(f32, f32)>> = vec![vec![]; c.lines.len()];
    let mut cursors = vec![];
    // new lines need room: everything under them starts higher, and moves down for each new line
    let mut rooms: Vec<(usize, (f32, f32, f32))> = vec![]; // (the last typed line of the block, when and how far)
    for t in &c.typed {
        let (a, b) = t.lines;
        let letters = |i: usize| edges[i].len() - indent(i);
        if t.by_line {
            rooms.push((b, ((t.at - ROOM).max(0.0), ROOM, (b - a + 1) as f32 * line_h)));
            let gap = t.dur.map_or(NEXT_LINE, |d| (d - LINE).max(0.0) / (b - a).max(1) as f32);
            for i in a..=b {
                let (at, n) = (t.at + (i - a) as f32 * gap, letters(i) as f32);
                typed[i] = edges[i][indent(i)..].iter().enumerate().map(|(k, e)| (at + LINE * (k + 1) as f32 / n, left + e)).collect();
            }
            continue;
        }
        let units = (a..=b).map(letters).sum::<usize>() as f32 + BREAK * (b - a) as f32;
        let step = t.dur.map_or(1.0 / SPEED, |d| d / units.max(1.0));
        let start_x = |i: usize| if indent(i) == 0 { 0.0 } else { edges[i][indent(i) - 1] };
        let mut at = t.at;
        let mut path = vec![(0.0, start_x(a), 0.0)];
        for i in a..=b {
            let y = (i - a) as f32 * line_h;
            if i == a {
                rooms.push((b, ((at - ROOM).max(0.0), ROOM, line_h)));
            } else {
                // like Enter in an editor
                path.push((at, start_x(i), y));
                rooms.push((b, (at, ROOM.min(BREAK * step), line_h)));
                at += BREAK * step;
            }
            for e in &edges[i][indent(i)..] {
                typed[i].push((at, left + e));
                path.push((at, *e, y));
                at += step;
            }
        }
        cursors.push((a, t.at, at, path));
    }

    let room = |i: usize| -> Vec<(f32, f32, f32)> { rooms.iter().filter(|r| r.0 < i).map(|r| r.1).collect() };

    // a mark ends at its `until`, or when the next one starts
    let mut marks: Vec<&Mark> = c.marks.iter().collect();
    marks.sort_by(|a, b| a.at.total_cmp(&b.at));
    let ends: Vec<Option<f32>> = (0..marks.len())
        .map(|i| {
            let next = marks.get(i + 1).map(|m| m.at);
            marks[i].until.map_or(next, |u| Some(next.map_or(u, |n| n.min(u))))
        })
        .collect();

    let mut els = window_in(c.colors, R::new(c.x, c.y, c.w, h), &c.title, o);
    let mut part = |prims, bbox, anim, track| {
        let parent = Some(els.0.len()); // the window: its entrance animation moves everything
        els.0.push(El { parent, track: Some(track), ..El::new(prims, bbox).anim(anim) });
    };

    for (m, end) in marks.iter().zip(&ends) {
        for (a, b) in &m.lines {
            let r = R::new(c.x + 18.0, line_y(*a), c.w - 36.0, (b - a + 1) as f32 * line_h);
            let bar = R::new(r.x, r.y, 6.0, r.h);
            let prims = vec![boxp(r, 8.0, Some(m.color.alpha(0.13)), None, false, vec![]), boxp(bar, 3.0, Some(m.color), None, false, vec![])];
            part(prims, r, Some(Anim { tin: m.at, kind: AnimKind::Fade, dur: 0.3, out: *end }), Track { room: room(*a), ..Default::default() });
        }
    }

    for (i, (text, typed)) in texts.iter().zip(typed).enumerate() {
        if text.glyphs.is_empty() {
            continue;
        }
        let mut fade = vec![];
        for (m, end) in marks.iter().zip(&ends) {
            let on = m.lines.iter().any(|(a, b)| (*a..=*b).contains(&i));
            fade.push((m.at, 0.3, if on { 1.0 } else { DIM }));
            if let Some(end) = end.filter(|e| marks.iter().all(|m| m.at != *e)) {
                fade.push((end, 0.3, 1.0));
            }
        }
        let track = Track { line: c.first + i, fade, room: room(i), typed, ..Default::default() };
        part(vec![plain(text, left, line_y(i))], R::new(left, line_y(i), text.w, line_h), None, track);
    }

    for (i, from, to, path) in cursors {
        let high = (size * 1.2).round();
        let r = R::new(left + 1.0, line_y(i) + ((line_h - high) / 2.0).round(), (grid.cell * 0.5).round(), high);
        let anim = Anim { tin: (from - ROOM).max(0.0), kind: AnimKind::Fade, dur: 0.1, out: Some(to + 0.5) };
        part(vec![boxp(r, 2.0, Some(theme().g), None, false, vec![])], r, Some(anim), Track { room: room(i), path, ..Default::default() });
    }
    els
}

#[cfg(test)]
mod tests {
    use crate::scene::{Built, Els};
    use std::path::Path;
    use tiny_skia::Pixmap;

    const FILE: &str = "[Container]\nImage=nginx -- a://b\n  # two\n  PublishPort=8080:80\n\n[Service]\nRestart=always\n";

    /// The elements for one `code` with these extra fields (YAML flow style). Always the same window.
    fn build(text: &str, more: &str) -> Els {
        crate::fonts::init().unwrap();
        let src = format!("scenes:\n  - name: s\n    dur: 20\n    elements:\n      - code: {{ x: 100, y: 100, w: 900, h: 500, size: 30, lang: ini, title: t, text: {text:?}{more} }}\n");
        let file = crate::scenefile::parse(Path::new("t.yaml"), &src).unwrap();
        crate::scenefile::build_file(file).unwrap().scenes.remove(0).els
    }

    fn picture(els: &Els, t: f32) -> Vec<u8> {
        let mut frame = Pixmap::new(1920, 1080).unwrap();
        Built::new(els, 1.0).unwrap().render(&mut frame, t);
        frame.data().to_vec()
    }

    #[test]
    fn typing_ends_at_the_same_picture() {
        let still = picture(&build(FILE, ""), 19.0);
        for how in ["type: [{ at: 1 }]", "type: [{ at: 1, by: line }]", "type: [{ lines: '2-4', at: 1 }, { lines: 6, at: 8 }]", "type: [{ lines: 6, at: 1 }, { lines: '1-2', at: 4, dur: 2 }]"] {
            let els = build(FILE, &format!(", {how}"));
            assert!(picture(&els, 19.0) == still, "{how}");
            assert!(picture(&els, 0.0) != still, "{how}");
        }
        // before the typing, the new lines are not there, and the lines below are higher
        let without: String = FILE.lines().enumerate().filter(|(i, _)| !(2..=3).contains(i)).map(|(_, l)| format!("{l}\n")).collect();
        for how in ["", ", by: line"] {
            let els = build(FILE, &format!(", type: [{{ lines: '3-4', at: 2{how} }}]"));
            assert!(picture(&els, 1.5) == picture(&build(&without, ""), 1.5), "{how}");
        }
        // after a mark, everything is as before
        assert!(picture(&build(FILE, ", mark: [{ lines: 2, at: 1, until: 5 }, { lines: '4,6', at: 3, until: 6 }]"), 19.0) == still);
    }

    #[test]
    fn typing_is_on_time() {
        let times = |more: &str, line: usize| -> Vec<f32> {
            let els = build(FILE, more);
            els.0.iter().filter_map(|e| e.track.as_ref()).find(|t| t.line == line).unwrap().typed.iter().map(|k| k.0).collect()
        };
        let t = times(", type: [{ lines: 1, at: 2 }]", 1);
        assert_eq!((t.len(), t[0]), (11, 2.0), "a letter each, and the first one exactly at `at`");
        assert!((t[1] - t[0] - 1.0 / super::SPEED).abs() < 1e-4);
        let t = times(", type: [{ lines: '3-4', at: 2, dur: 3 }]", 4);
        assert_eq!(t.len(), 19, "the spaces at the start are not typed");
        assert!(*t.last().unwrap() < 5.0 && *t.last().unwrap() > 4.8, "{t:?}");
        let t = times(", type: [{ at: 1, dur: 2, by: line }]", 7);
        assert!((t.last().unwrap() - 3.0).abs() < 0.01, "{t:?}");
    }

    #[test]
    fn letters_stay_on_their_grid() {
        // `--` and `://` are not joined, and every letter has the same width
        let els = build(FILE, ", type: [{ lines: 2, at: 1 }]");
        let edges: Vec<f32> = els.0.iter().filter_map(|e| e.track.as_ref()).find(|t| t.line == 2).unwrap().typed.iter().map(|k| k.1).collect();
        assert_eq!(edges.len(), "Image=nginx -- a://b".len());
        assert!(edges.windows(2).all(|w| (w[1] - w[0] - 18.0).abs() < 0.01), "{edges:?}");
    }

    #[test]
    fn the_size_fits_the_window() {
        let size = |lines: usize, letters: usize, h: Option<f32>| {
            let line = vec![('x', crate::theme::theme().w); letters];
            super::fit(&super::Code { x: 0.0, y: 100.0, w: 1000.0, h, title: String::new(), lines: vec![line; lines], colors: crate::theme::WindowColors::brand(), first: 1, size: None, typed: vec![], marks: vec![] })
        };
        assert_eq!(size(3, 10, None), (40.0, 60.0));
        assert_eq!(size(3, 60, None).0, 25.0, "the longest line decides");
        let (s, line_h) = size(30, 10, None);
        assert!(s < 30.0 && 30.0 * line_h <= 1080.0 - 150.0 - super::BAR, "or the number of lines: {s} {line_h}");
        assert_eq!(size(90, 10, None).0, 18.0, "never smaller than this; then `motion check` warns");
        assert!(size(5, 10, Some(260.0)).0 < 40.0);
    }
}
