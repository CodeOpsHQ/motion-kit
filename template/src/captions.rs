// SPDX-License-Identifier: MIT
//! `captions`: the words of a voice, a few at a time, with the word that is being said in color.
//! Every spoken word is one element with the whole group on it: a group never moves while it is read.
use crate::fonts::Family;
use crate::paint::{R, Rgba};
use crate::scene::{El, Els, Prim, Track};
use crate::text::{Flow, Item, TStyle, glyph_paths, layout};
use crate::theme::theme;
use serde::Deserialize;
use std::ops::Range;

/// The size of the letters, and how many words there are at once.
pub const SIZE: f32 = 38.0;
pub const WORDS: usize = 3;
/// A group has at most this many letters for each of its words (three words: 21).
const LETTERS: usize = 7;
/// A word without an end is said at most this long.
const SAID: f32 = 0.9;
/// A group stays this long after its last word, if the next one doesn't come earlier.
const STAY: f32 = 0.7;
/// The dark edge around the letters, for a size of 1. Half of it is outside.
const EDGE: f32 = 0.37;
const LINE: f32 = 1.2;

/// One word of the file. More fields are fine: speech tools also write how sure they are.
#[derive(Clone, Debug, Deserialize)]
pub struct Word {
    pub word: String,
    pub start: f32,
    pub end: Option<f32>,
}

pub struct Captions {
    pub words: Vec<Word>,
    /// Where the lines are centered: left edge, top, width.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub size: f32,
    pub color: Rgba,
    /// Words in a group.
    pub max: usize,
}

/// Reads `[{ "word": "Hello", "start": 0.4, "end": 0.8 }, …]`.
pub fn parse(src: &str) -> Result<Vec<Word>, String> {
    let all: Vec<Word> = serde_json::from_str(src).map_err(|e| format!("{e}; it has to be a list like [{{ \"word\": \"Hello\", \"start\": 0.4, \"end\": 0.8 }}]"))?;
    let words: Vec<Word> = all.into_iter().map(|w| Word { word: w.word.split_whitespace().collect::<Vec<_>>().join(" "), ..w }).filter(|w| !w.word.is_empty()).collect();
    if words.is_empty() {
        return Err("there are no words in it".into());
    }
    let mut before = 0.0;
    for (i, w) in words.iter().enumerate() {
        let what = |problem: &str| Err(format!("word {} ({:?}, {} s) {problem}", i + 1, w.word, w.start));
        if w.start < before {
            return what(if i == 0 { "starts before 0 s" } else { "starts before the word in front of it" });
        }
        if w.end.is_some_and(|e| e < w.start) {
            return what("ends before it starts");
        }
        before = w.start;
    }
    Ok(words)
}

/// A comma or the end of a sentence comes after this word, maybe inside quotes or brackets.
fn pause(word: &str) -> bool {
    // in "jq ." and "cd .." the dots are a part of the command
    if word.rsplit_once(' ').is_some_and(|(_, end)| !end.contains(char::is_alphanumeric)) {
        return false;
    }
    word.trim_end_matches(['"', '\'', '”', '’', ')', ']']).ends_with(['.', ',', ':', ';', '?', '!', '…'])
}

/// Which words are on the screen together.
fn groups(words: &[Word], max: usize) -> Vec<Range<usize>> {
    let letters = |r: Range<usize>| words[r.clone()].iter().map(|w| w.word.chars().count()).sum::<usize>() + r.len() - 1;
    let fits = |r: Range<usize>| letters(r) <= LETTERS * max;
    let mut out = vec![];
    let mut from = 0;
    for i in 0..words.len() {
        if from < i && !fits(from..i + 1) {
            out.push(from..i);
            from = i;
        }
        // the last word of a sentence comes along, if there is space, instead of standing alone
        let one_more = words.get(i + 1).is_some_and(|w| pause(&w.word)) && fits(from..i + 2);
        if pause(&words[i].word) || (i + 1 - from >= max && !one_more) {
            out.push(from..i + 1);
            from = i + 1;
        }
    }
    if from < words.len() {
        out.push(from..words.len());
    }
    out
}

pub fn captions(c: &Captions) -> Els {
    let mut st = TStyle::new(Family::Inter, 800, c.size, theme().w);
    st.lh = Some(LINE);
    let flow = Flow { width: Some(c.w), avail: c.w, nowrap: false, center: true };
    let mut els = Els::new();
    let groups = groups(&c.words, c.max);
    for (n, g) in groups.iter().enumerate() {
        let next = groups.get(n + 1).map_or(f32::INFINITY, |g| c.words[g.start].start);
        for i in g.clone() {
            let w = &c.words[i];
            let to = if i + 1 < g.end { c.words[i + 1].start } else { (w.end.unwrap_or(next.min(w.start + SAID)) + STAY).min(next) };
            if to <= w.start {
                continue;
            }
            let mut items = vec![];
            for k in g.clone() {
                if k > g.start {
                    items.push(Item::Text(" ".into(), st));
                }
                // a word with a space in it ("--cmd cd") stays on one line
                items.push(Item::Text(c.words[k].word.replace(' ', "\u{a0}"), TStyle { color: if k == i { c.color } else { st.color }, ..st }));
            }
            let l = layout(&items, &st, &flow);
            let letters = glyph_paths(&l, c.x, c.y, 0);
            let mut prims: Vec<Prim> = letters.iter().map(|(path, _)| Prim::Stroke { path: path.clone(), color: theme().bg, width: c.size * EDGE }).collect();
            prims.push(Prim::Glyphs { fills: letters, stroke: None, glow: None });
            els.0.push(El { track: Some(Track { show: Some((w.start, to)), ..Default::default() }), ..El::new(prims, R::new(c.x, c.y, c.w, l.h)) });
        }
    }
    els
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Built;
    use tiny_skia::Pixmap;

    /// Words that start every 0.4 s, from 1 s on. `_` is a space inside a word.
    fn voice(text: &str) -> Vec<Word> {
        text.split_whitespace().enumerate().map(|(i, w)| Word { word: w.replace('_', " "), start: 1.0 + 0.4 * i as f32, end: None }).collect()
    }

    fn grouped(words: &[Word], max: usize) -> String {
        groups(words, max).into_iter().map(|g| words[g].iter().map(|w| w.word.replace(' ', "_")).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("|")
    }

    fn built(words: &str, more: &str) -> Els {
        crate::fonts::init().unwrap();
        let dir = std::env::temp_dir().join(format!("motion-captions-{}-{:?}", std::process::id(), std::thread::current().id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("w.json"), words).unwrap();
        let src = format!("size: 1080x1920\nscenes: [{{ name: s, dur: 9, elements: [{{ captions: {{ file: w.json, y: 1300{more} }} }}] }}]");
        std::fs::write(dir.join("t.yaml"), src).unwrap();
        let els = crate::scenefile::load(&dir.join("t.yaml")).unwrap().scenes.remove(0).els;
        std::fs::remove_dir_all(&dir).unwrap();
        els
    }

    fn times(els: &Els) -> Vec<(f32, f32)> {
        els.0.iter().map(|e| e.track.as_ref().unwrap().show.unwrap()).collect()
    }

    fn picture(els: &Els, t: f32) -> Vec<u8> {
        let mut frame = Pixmap::new(1080, 1920).unwrap();
        Built::new(els, 1.0).unwrap().render(&mut frame, t);
        frame.data().to_vec()
    }

    #[test]
    fn groups_follow_the_sentences() {
        // the groups of real videos
        for text in [
            "Jump to any|folder in three|letters.|Find a command|from last month.|See exactly what's|eating your disk.|Read JSON,|diffs and READMEs|like a human.",
            "zoxide fixes that.|It remembers every|folder you visit,|and ranks them|by how often|and how recently|you went there.",
            "Your disk is full.|dust just shows you.|One command,|and you get|a tree.|hyperfine benchmarks|any command.",
            "fd and a name.|cd_.. goes up.|Press Ctrl-B,|then a number.",
        ] {
            assert_eq!(grouped(&voice(&text.replace('|', " ")), 3), text);
        }
        assert_eq!(grouped(&voice("He said \"stop.\" Then (maybe?) he left"), 3), "He said \"stop.\"|Then (maybe?)|he left");
        assert_eq!(grouped(&voice("one two three four five six seven"), 5), "one two three four five|six seven");
        assert_eq!(grouped(&voice("one two three"), 1), "one|two|three");
        assert_eq!(grouped(&voice("a averyveryveryveryverylongword b"), 3), "a|averyveryveryveryverylongword|b");
    }

    #[test]
    fn a_word_is_there_until_the_next_one() {
        let els = built(r#"[{"word":" See","start":1,"end":1.2,"probability":0.9},{"word":"this.","start":1.5,"end":2},{"word":"","start":2},{"word":"Then","start":2.4},{"word":"stop.","start":5},{"word":"Bye","start":8}]"#, "");
        // "this." would stay until 2.7, but the next group comes; "Then" waits for its sentence; 5 + 0.9 + 0.7
        let want = [(1.0, 1.5), (1.5, 2.4), (2.4, 5.0), (5.0, 6.6), (8.0, 9.6)];
        assert!(times(&els).len() == 5 && times(&els).iter().zip(want).all(|(a, b)| (a.0 - b.0).abs() < 1e-4 && (a.1 - b.1).abs() < 1e-4), "{:?}", times(&els));
        let empty = picture(&Els::new(), 0.0);
        for (t, there) in [(0.99, false), (1.0, true), (2.39, true), (6.59, true), (6.61, false), (7.99, false), (8.0, true)] {
            assert_eq!(picture(&els, t) != empty, there, "{t}");
        }
        assert!(picture(&els, 1.1) == picture(&els, 1.49) && picture(&els, 1.49) != picture(&els, 1.5));
    }

    #[test]
    fn only_the_color_moves() {
        let words = r#"[{"word":"Use","start":0},{"word":"command","start":1},{"word":"--cmd cd","start":2}]"#;
        let els = built(words, ", color: w"); // all words white: nothing may change
        assert!(picture(&els, 0.5) == picture(&els, 1.5) && picture(&els, 1.5) == picture(&els, 2.5));
        let lines = |more: &str| (built(words, more).0[0].bbox.h / 45.0).round(); // 38 * 1.2 = 45.6
        assert_eq!((lines(""), lines(", w: 360"), lines(", w: 180")), (1.0, 2.0, 3.0), "a word with a space in it is not broken");
    }

    #[test]
    fn says_what_is_wrong_in_the_file() {
        for (src, want) in [
            ("{}", "it has to be a list like"),
            (r#"[{"text":"a","start":1}]"#, "missing field `word`"),
            ("[]", "no words"),
            (r#"[{"word":"a","start":2},{"word":"b","start":1}]"#, "word 2 (\"b\", 1 s) starts before the word in front of it"),
            (r#"[{"word":"a","start":-1}]"#, "before 0 s"),
            (r#"[{"word":"a","start":2,"end":1}]"#, "ends before it starts"),
        ] {
            let got = parse(src).unwrap_err();
            assert!(got.contains(want), "{got}");
        }
    }
}
