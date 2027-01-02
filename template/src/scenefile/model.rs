// SPDX-License-Identifier: MIT
//! The scene file data model, shared by the YAML, TOML and RON syntaxes. Doc comments here become
//! descriptions in the JSON Schema (`motion schema`), so they are written for scene authors.
use indexmap::IndexMap;
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer};
use std::borrow::Cow;
use std::fmt;

/// A number: a literal (`160`, `1.5`) or an expression string using variables and math,
/// e.g. `"$x0 + $w + 8"`, `"max($a, 2) * 3"`. Built-in variables: `$W`, `$H` (canvas size).
#[derive(Debug, Clone, PartialEq)]
pub enum Num {
    Lit(f64),
    Expr(String),
}

impl<'de> Deserialize<'de> for Num {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Num, D::Error> {
        struct V;
        impl Visitor<'_> for V {
            type Value = Num;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a number or an expression string like \"$x + 10\"")
            }
            fn visit_f64<E: de::Error>(self, v: f64) -> Result<Num, E> {
                Ok(Num::Lit(v))
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Num, E> {
                Ok(Num::Lit(v as f64))
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Num, E> {
                Ok(Num::Lit(v as f64))
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Num, E> {
                Ok(Num::Expr(v.to_string()))
            }
        }
        d.deserialize_any(V)
    }
}

impl JsonSchema for Num {
    fn schema_name() -> Cow<'static, str> {
        "Num".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "A number, or an expression string such as \"$x0 + $w + 8\" (variables from `vars`, + - * / %, parentheses, min/max/round/floor/ceil/abs, built-ins $W and $H).",
            "anyOf": [{ "type": "number" }, { "type": "string" }]
        })
    }
}

/// A font weight key in `fonts:` (accepts `700` or `"700"`, since TOML keys are strings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Weight(pub u16);

impl<'de> Deserialize<'de> for Weight {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Weight, D::Error> {
        struct V;
        impl Visitor<'_> for V {
            type Value = Weight;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a font weight such as 400 or 700")
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Weight, E> {
                u16::try_from(v).map(Weight).map_err(|_| E::custom("font weight out of range"))
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Weight, E> {
                u16::try_from(v).map(Weight).map_err(|_| E::custom("font weight out of range"))
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Weight, E> {
                v.trim().parse().map(Weight).map_err(|_| E::custom(format!("font weight must be a number, got {v:?}")))
            }
        }
        d.deserialize_any(V)
    }
}

impl JsonSchema for Weight {
    fn schema_name() -> Cow<'static, str> {
        "Weight".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({ "type": "string", "pattern": "^[0-9]+$" })
    }
}

/// Entrance animation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AnimName {
    /// Slide up 36 px and fade in (default).
    Up,
    /// Slide in from the left (50 px) and fade in.
    Left,
    /// Scale from 82 % with a slight overshoot.
    Pop,
    /// Fade in only.
    Fade,
    /// Reveal left to right (typing effect).
    Wipe,
    /// Rotate continuously (spinners).
    Spin,
}

/// Icon shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum IconKind {
    /// Green circle with a check mark.
    Check,
    /// Orange circle with a cross.
    Cross,
    /// Orange warning triangle.
    Warn,
}

/// How a picture fits into `w` x `h`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Fit {
    /// All of the picture is visible, as large as it fits, in the middle (default).
    Contain,
    /// Fills all of `w` x `h`; what is too much on two sides is cut off.
    Cover,
}

/// `-webkit-text-stroke` (outlined text; combine with `color: transparent`).
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StrokeDef {
    pub width: Num,
    pub color: String,
}

/// Soft text glow (`text-shadow: 0 0 blur color`).
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GlowDef {
    pub blur: Num,
    pub color: String,
}

/// Box border.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BorderDef {
    pub width: Num,
    pub color: String,
}

/// CSS box-shadow (`x y blur spread color`). The first shadow in the list is drawn on top.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ShadowDef {
    #[serde(default)]
    pub x: Option<Num>,
    #[serde(default)]
    pub y: Option<Num>,
    #[serde(default)]
    pub blur: Option<Num>,
    #[serde(default)]
    pub spread: Option<Num>,
    pub color: String,
}

/// A point `[x, y]`.
pub type Point = Vec<Num>;

/// Defines an element struct with the shared animation fields `in`, `anim`, `dur`, `out`.
macro_rules! element {
    ($(#[$m:meta])* $name:ident { $($(#[$fm:meta])* $f:ident : $t:ty),* $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Deserialize, JsonSchema)]
        #[serde(deny_unknown_fields)]
        pub struct $name {
            $($(#[$fm])* pub $f: $t,)*
            /// Time in seconds when the element appears (with its animation). Omit to show it from the start.
            #[serde(rename = "in", default)]
            pub tin: Option<Num>,
            /// Entrance animation (default `up`).
            #[serde(default)]
            pub anim: Option<AnimName>,
            /// Animation duration in seconds (default 0.6).
            #[serde(default)]
            pub dur: Option<Num>,
            /// Time in seconds when the element fades out (0.35 s).
            #[serde(default)]
            pub out: Option<Num>,
        }
    };
}

element! {
    /// Text at (x, y) = top-left of its box. Supports markup: `<span class="g o b w gr mono">`,
    /// `<span style="font-family:Inter;font-weight:800;font-size:36px;color:#hex">`, `<br>`, `&amp;` `&gt;` `&nbsp;`.
    /// Defaults: Inter 700, 48 px, white, line-height 1.15.
    Text {
        x: Num,
        y: Num,
        text: String,
        /// Font size in px (default 48).
        #[serde(default)] size: Option<Num>,
        /// Font weight: 600, 700, 800 or 900 (default 700).
        #[serde(default)] weight: Option<Num>,
        /// Use JetBrains Mono instead of Inter.
        #[serde(default)] mono: Option<bool>,
        /// Text color (default white `w`).
        #[serde(default)] color: Option<String>,
        /// Box width; text wraps inside it and `center` centers in it.
        #[serde(default)] w: Option<Num>,
        /// Center the text in its box (`w`).
        #[serde(default)] center: Option<bool>,
        /// Letter spacing in px.
        #[serde(default)] ls: Option<Num>,
        /// Line height multiplier (default 1.15).
        #[serde(default)] lh: Option<Num>,
        /// Never wrap.
        #[serde(default)] nowrap: Option<bool>,
        /// Outline (text stroke).
        #[serde(default)] stroke: Option<StrokeDef>,
        /// Soft glow around the text.
        #[serde(default)] glow: Option<GlowDef>,
    }
}

/// Headline. Defaults: (80, 100), 76 px, weight 900, letter spacing -1.5, slides up at 0.15 s.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Title {
    pub text: String,
    #[serde(default)]
    pub x: Option<Num>,
    #[serde(default)]
    pub y: Option<Num>,
    /// Font size in px (default 76).
    #[serde(default)]
    pub size: Option<Num>,
    #[serde(default)]
    pub w: Option<Num>,
    #[serde(default)]
    pub center: Option<bool>,
    #[serde(default)]
    pub color: Option<String>,
    /// Appear time in seconds (default 0.15).
    #[serde(rename = "in", default)]
    pub tin: Option<Num>,
}

element! {
    /// Rounded diagram box with a mono title and an optional subtitle, centered.
    Node {
        x: Num, y: Num, w: Num, h: Num,
        /// Title (JetBrains Mono 800, 40 px). Markup allowed.
        title: String,
        /// Subtitle (Inter 600, 26 px, gray). Markup allowed.
        #[serde(default)] sub: Option<String>,
        /// Border color (default `line`).
        #[serde(default)] color: Option<String>,
        /// Title size in px (default 40).
        #[serde(default)] tsize: Option<Num>,
        /// Title color (default white).
        #[serde(default)] tcolor: Option<String>,
        /// Subtitle size in px (default 26).
        #[serde(default)] ssize: Option<Num>,
        /// Dashed border.
        #[serde(default)] dashed: Option<bool>,
        /// Colored glow around the box.
        #[serde(default)] glow: Option<bool>,
    }
}

element! {
    /// Empty rounded panel with a shadow (put text on top with separate elements).
    Card {
        x: Num, y: Num, w: Num, h: Num,
        /// Border color (default `line`).
        #[serde(default)] color: Option<String>,
        /// Background (default rgba(10,16,32,0.9)).
        #[serde(default)] bg: Option<String>,
    }
}

element! {
    /// Pill badge. Width fits the text unless `w` is given.
    Chip {
        x: Num, y: Num,
        /// Height in px.
        h: Num,
        text: String,
        /// Color (default green `g`).
        #[serde(default)] color: Option<String>,
        /// Solid chip (dark text) instead of outlined.
        #[serde(default)] fill: Option<bool>,
        /// Fixed width in px.
        #[serde(default)] w: Option<Num>,
        /// Font size in px (default 30).
        #[serde(default)] size: Option<Num>,
    }
}

element! {
    /// One-line terminal / code box (JetBrains Mono 700). Each top-level `<span>` is centered vertically on its own.
    Codebox {
        x: Num, y: Num, w: Num, h: Num,
        /// Content, e.g. `<span class="g">$</span>&nbsp;<span class="w">podman ps</span>`.
        text: String,
        /// Font size in px (default 48).
        #[serde(default)] size: Option<Num>,
        /// Center the text horizontally.
        #[serde(default)] center: Option<bool>,
        /// Border color (default `line`).
        #[serde(default)] color: Option<String>,
    }
}

element! {
    /// Check / cross / warning icon, `size` px square (top-left at x, y).
    Icon {
        kind: IconKind,
        x: Num, y: Num,
        /// Size in px (default 48).
        #[serde(default)] size: Option<Num>,
    }
}

element! {
    /// A picture from a file: PNG, JPG, WebP or SVG. It is never stretched: with only `w` or only `h`, the
    /// other one comes from the shape of the picture.
    Image {
        x: Num, y: Num,
        /// The picture. Its path starts at the folder of the scene file.
        file: String,
        /// Width in px (give `w`, `h` or both).
        #[serde(default)] w: Option<Num>,
        /// Height in px.
        #[serde(default)] h: Option<Num>,
        /// With both `w` and `h`: `contain` shows all of the picture in the middle (default), `cover` fills them and cuts off the rest.
        #[serde(default)] fit: Option<Fit>,
        /// Show only this part: `[x, y, w, h]` in the picture's own pixels.
        #[serde(default)] crop: Option<Vec<Num>>,
        /// Enlarge with hard edges, every pixel a square (to show the pixels of a screenshot). Default: smooth.
        #[serde(default)] pixels: Option<bool>,
        /// Corner radius in px.
        #[serde(default)] radius: Option<Num>,
        /// Border on the edge of the picture.
        #[serde(default)] border: Option<BorderDef>,
        /// Shadows behind the picture, like those of `box`.
        #[serde(default)] shadows: Option<Vec<ShadowDef>>,
    }
}

element! {
    /// Numbered circle.
    Number {
        x: Num, y: Num,
        /// The number shown.
        n: Num,
        /// Diameter in px (default 84).
        #[serde(default)] size: Option<Num>,
        /// Color (default green).
        #[serde(default)] color: Option<String>,
    }
}

/// Arrow that draws itself, then its head fades in. Give `from` + `to`, or `points` for an elbow path.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Arrow {
    #[serde(default)]
    pub from: Option<Point>,
    #[serde(default)]
    pub to: Option<Point>,
    /// Polyline points `[[x, y], …]` (at least 2); the head is at the last point.
    #[serde(default)]
    pub points: Option<Vec<Point>>,
    /// Color (default gray `gr`).
    #[serde(default)]
    pub color: Option<String>,
    /// Line width in px (default 5).
    #[serde(default)]
    pub width: Option<Num>,
    /// Time in seconds when it starts drawing (default 0).
    #[serde(rename = "in", default)]
    pub tin: Option<Num>,
    /// Drawing duration in seconds (default 0.6).
    #[serde(default)]
    pub dur: Option<Num>,
}

/// Line (polyline) that draws itself, no head.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Line {
    /// Points `[[x, y], …]` (at least 2).
    pub points: Vec<Point>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub width: Option<Num>,
    #[serde(rename = "in", default)]
    pub tin: Option<Num>,
    #[serde(default)]
    pub dur: Option<Num>,
}

/// Strike-through line (8 px) that grows from the left.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Strike {
    pub x: Num,
    pub y: Num,
    pub w: Num,
    pub color: String,
    #[serde(rename = "in", default)]
    pub tin: Option<Num>,
    /// Grow duration in seconds (default 0.5).
    #[serde(default)]
    pub dur: Option<Num>,
}

/// Rounded bar that grows from the left.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Bar {
    pub x: Num,
    pub y: Num,
    pub w: Num,
    pub h: Num,
    pub color: String,
    #[serde(rename = "in", default)]
    pub tin: Option<Num>,
    /// Grow duration in seconds (default 0.8).
    #[serde(default)]
    pub dur: Option<Num>,
}

element! {
    /// Generic box: background, border, radius, shadows (dividers, frames, highlights).
    BoxEl {
        x: Num, y: Num, w: Num, h: Num,
        #[serde(default)] bg: Option<String>,
        #[serde(default)] border: Option<BorderDef>,
        /// Corner radius in px.
        #[serde(default)] radius: Option<Num>,
        /// Dashed border.
        #[serde(default)] dashed: Option<bool>,
        #[serde(default)] shadows: Option<Vec<ShadowDef>>,
    }
}

element! {
    /// Card with a macOS-style title bar (traffic lights + a file name).
    Window {
        x: Num, y: Num, w: Num, h: Num,
        /// Name shown in the title bar.
        title: String,
    }
}

element! {
    /// Loading spinner (gray ring + green arc), `size` px square. Use `anim: spin` and `out`.
    Spinner {
        x: Num, y: Num,
        /// Size in px (default 120).
        #[serde(default)] size: Option<Num>,
    }
}

/// The words of a voice, a few at a time, with the word that is being said in color. They are centered in the
/// picture, and a comma or the end of a sentence starts a new group. The times begin at the start of the scene.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Captions {
    /// The words with their times in seconds (JSON): `[{ "word": "Hello", "start": 0.4, "end": 0.8 }, …]`.
    /// `end` can be left out. Its path starts at the folder of the scene file.
    pub file: String,
    /// Top of the first line in px.
    pub y: Num,
    /// Font size in px (default 40).
    #[serde(default)]
    pub size: Option<Num>,
    /// Color of the word that is being said (default green `g`).
    #[serde(default)]
    pub color: Option<String>,
    /// How many words are there at once (default 3).
    #[serde(default)]
    pub words: Option<Num>,
    /// Width in px: longer groups get a second line (default 76% of the picture).
    #[serde(default)]
    pub w: Option<Num>,
}

/// One visual element. Write it as `- kind: { fields }` (YAML), `kind = { … }` (TOML) or `kind(…)` (RON).
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Element {
    Text(Text),
    /// Top-left section label in green mono caps, e.g. "03 · FIXING THE FRICTION".
    Label(String),
    Title(Title),
    Node(Node),
    Card(Card),
    Chip(Chip),
    Codebox(Codebox),
    Code(Code),
    Keys(Keys),
    Captions(Captions),
    Icon(Icon),
    Image(Image),
    Number(Number),
    Arrow(Arrow),
    Line(Line),
    Strike(Strike),
    Bar(Bar),
    #[serde(rename = "box")]
    Box(BoxEl),
    Window(Window),
    Spinner(Spinner),
}

impl Element {
    pub fn kind(&self) -> &'static str {
        match self {
            Element::Text(_) => "text",
            Element::Label(_) => "label",
            Element::Title(_) => "title",
            Element::Node(_) => "node",
            Element::Card(_) => "card",
            Element::Chip(_) => "chip",
            Element::Codebox(_) => "codebox",
            Element::Code(_) => "code",
            Element::Keys(_) => "keys",
            Element::Captions(_) => "captions",
            Element::Icon(_) => "icon",
            Element::Image(_) => "image",
            Element::Number(_) => "number",
            Element::Arrow(_) => "arrow",
            Element::Line(_) => "line",
            Element::Strike(_) => "strike",
            Element::Bar(_) => "bar",
            Element::Box(_) => "box",
            Element::Window(_) => "window",
            Element::Spinner(_) => "spinner",
        }
    }
}

/// Keyboard keys in a panel, with an optional text after them: `[Ctrl] [B]  my prefix`. The width comes
/// from the text. The keys pop in one after another, then the text fades in.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Keys {
    /// Left edge in px. Omit to center the panel in the picture.
    #[serde(default)]
    pub x: Option<Num>,
    pub y: Num,
    /// The keys, in the order they are pressed, e.g. `["Ctrl", "B"]` or `["Ctrl+Space", "z"]`. Plain text, no markup.
    pub keys: Vec<String>,
    /// What the keys do, written after them. Markup allowed.
    #[serde(default)]
    pub text: Option<String>,
    /// Color of the border and the text (default green `g`).
    #[serde(default)]
    pub color: Option<String>,
    /// Font size in px (default 44). The keys and the panel (128 px high) grow with it.
    #[serde(default)]
    pub size: Option<Num>,
    /// Time in seconds when the panel appears. Omit to show everything from the start.
    #[serde(rename = "in", default)]
    pub tin: Option<Num>,
    /// Time in seconds when everything fades out (0.35 s).
    #[serde(default)]
    pub out: Option<Num>,
}

/// Lines of a file: a number (`7`), a range (`"7-9"`) or several (`"3, 7-9"`).
#[derive(Debug, Clone, PartialEq)]
pub struct Lines(pub Vec<(usize, usize)>);

impl std::str::FromStr for Lines {
    type Err = String;
    fn from_str(s: &str) -> Result<Lines, String> {
        let one = |p: &str| -> Option<(usize, usize)> {
            let (a, b) = p.split_once('-').unwrap_or((p, p));
            let (a, b) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
            (a >= 1 && a <= b).then_some((a, b))
        };
        s.split(',').map(one).collect::<Option<Vec<_>>>().map(Lines).ok_or_else(|| format!("lines are a number like 7 or a range like \"7-9\" (the first line is 1), got {s:?}"))
    }
}

impl<'de> Deserialize<'de> for Lines {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Lines, D::Error> {
        struct V;
        impl Visitor<'_> for V {
            type Value = Lines;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a line number like 7 or a range like \"7-9\"")
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Lines, E> {
                self.visit_str(&v.to_string())
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Lines, E> {
                self.visit_str(&v.to_string())
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Lines, E> {
                v.parse().map_err(E::custom)
            }
        }
        d.deserialize_any(V)
    }
}

impl JsonSchema for Lines {
    fn schema_name() -> Cow<'static, str> {
        "Lines".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "Lines of the file: a number (7), a range (\"7-9\") or several (\"3, 7-9\"). The first line is 1.",
            "anyOf": [{ "type": "integer", "minimum": 1 }, { "type": "string" }]
        })
    }
}

/// Color theme for `code`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum CodeTheme {
    /// The default.
    TokyonightNight,
    CatppuccinMocha,
    CatppuccinMacchiato,
    CatppuccinFrappe,
    CatppuccinLatte,
    Dracula,
    GruvboxDark,
    GruvboxLight,
    Nord,
    OneDark,
    OneLight,
    Monokai,
    SolarizedDark,
    SolarizedLight,
    GithubLight,
}

/// How the lines are typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TypeBy {
    /// Letter by letter with a cursor (default).
    Letter,
    /// Line after line, quickly: for long files.
    Line,
}

/// Lines of `code` that are typed while the scene runs. The lines below move down to make room.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TypeDef {
    /// Which lines of the file. Omit `lines` and `find` to type everything.
    #[serde(default, alias = "line")]
    pub lines: Option<Lines>,
    /// Instead of `lines`: the line with this text in it.
    #[serde(default)]
    pub find: Option<String>,
    /// Time in seconds when the typing starts.
    pub at: Num,
    /// How many seconds the typing takes (default: 25 letters per second).
    #[serde(default)]
    pub dur: Option<Num>,
    /// `letter` (default) or `line`.
    #[serde(default)]
    pub by: Option<TypeBy>,
}

/// Lines of `code` that light up, while the others get darker.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MarkDef {
    /// Which lines of the file.
    #[serde(default, alias = "line")]
    pub lines: Option<Lines>,
    /// Instead of `lines`: the line with this text in it. Still right when the file gets new lines.
    #[serde(default)]
    pub find: Option<String>,
    /// Time in seconds when the lines light up.
    pub at: Num,
    /// Time in seconds when it ends (default: when the next mark starts, or never).
    #[serde(default)]
    pub until: Option<Num>,
    /// Color (default green `g`; `o` for a warning).
    #[serde(default)]
    pub color: Option<String>,
}

element! {
    /// A code window with the lines of a real file, in color. Lines can be typed (`type`) and light up
    /// (`mark`). Line numbers are always those of the file.
    Code {
        x: Num, y: Num, w: Num,
        /// Window height in px (default: as high as the lines need).
        #[serde(default)] h: Option<Num>,
        /// The file to show. Its path starts at the folder of the scene file.
        #[serde(default)] file: Option<String>,
        /// The code itself, instead of `file`. Plain text, no markup.
        #[serde(default)] text: Option<String>,
        /// Text in the title bar (default: the file name).
        #[serde(default)] title: Option<String>,
        /// Show only these lines, e.g. `"5-20"`.
        #[serde(default)] lines: Option<Lines>,
        /// Language for the colors, as a name or a file ending: `rust`, `sh`, `yaml`, `conf` … (default: from the file name).
        #[serde(default)] lang: Option<String>,
        /// Color theme of the window (default: the file's `code_theme`, or tokyonight-night). Dark: tokyonight-night,
        /// catppuccin-mocha, catppuccin-macchiato, catppuccin-frappe, dracula, gruvbox-dark, nord, one-dark, monokai,
        /// solarized-dark. Light: catppuccin-latte, gruvbox-light, one-light, solarized-light, github-light.
        #[serde(default)] theme: Option<CodeTheme>,
        /// Letter size in px (default: as big as fits, 18 to 40).
        #[serde(default)] size: Option<Num>,
        /// Lines that are typed, e.g. `[{ lines: "7-8", at: 3.2 }]`.
        #[serde(rename = "type", default)] typed: Vec<TypeDef>,
        /// Lines that light up, e.g. `[{ lines: 7, at: 5 }]` or `[{ find: "PublishPort", at: 5 }]`.
        #[serde(default)] mark: Vec<MarkDef>,
    }
}

/// Chapter title card ("CHAPTER n", outlined number, title, green bar, subtitle). Scene length defaults to 3.5 s.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Chapter {
    pub n: u32,
    pub title: String,
    pub sub: String,
}

/// One scene = one output clip.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SceneDef {
    /// Output file name (without extension), e.g. "05_ch1_who-runs-containers".
    pub name: String,
    /// Length in seconds (required unless `chapter` is used).
    #[serde(default)]
    pub dur: Option<Num>,
    /// Variables for this scene (they can use the file's variables).
    #[serde(default)]
    pub vars: IndexMap<String, Num>,
    /// Chapter card shorthand; `elements` are drawn on top of it.
    #[serde(default)]
    pub chapter: Option<Chapter>,
    /// Elements in paint order (later ones on top).
    #[serde(default)]
    pub elements: Vec<Element>,
}

/// `true` / `false`, or a table of options.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Toggle<T> {
    On(bool),
    With(T),
}

/// Background grid options.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GridDef {
    /// Line color (default green `g`).
    #[serde(default)]
    pub color: Option<String>,
    /// Line opacity (default 0.06).
    #[serde(default)]
    pub opacity: Option<Num>,
}

/// Background glow options.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GlowBgDef {
    /// Glow color (default green `g`).
    #[serde(default)]
    pub color: Option<String>,
    /// Glow opacity at its center (default 0.12).
    #[serde(default)]
    pub opacity: Option<Num>,
}

/// Background base: `default` (navy gradient), `none` (transparent), a color, or 3 gradient stop colors.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum BaseDef {
    Named(String),
    Stops(Vec<String>),
}

/// Background options (the animated grid + glow loop behind every scene).
#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BackgroundDef {
    #[serde(default)]
    pub base: Option<BaseDef>,
    #[serde(default)]
    pub grid: Option<Toggle<GridDef>>,
    #[serde(default)]
    pub glow: Option<Toggle<GlowBgDef>>,
}

/// A font family: one variable font file, or weight → file (e.g. `700: fonts/Bold.ttf`). Paths are relative to the scene file.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum FontFamilyDef {
    Variable(String),
    Weights(IndexMap<Weight, String>),
}

/// Replace the built-in fonts (Inter for `sans`, JetBrains Mono for `mono`).
#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FontsDef {
    #[serde(default)]
    pub sans: Option<FontFamilyDef>,
    #[serde(default)]
    pub mono: Option<FontFamilyDef>,
}

/// A CodeOps motion scene file: settings plus a list of scenes (one video).
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SceneFile {
    /// JSON Schema reference for editors (ignored).
    #[serde(rename = "$schema", default)]
    #[allow(dead_code)]
    pub schema: Option<String>,
    /// Canvas size in CSS px, e.g. "1920x1080" (default) or "1080x1920". `--scale 2` renders it at double resolution.
    #[serde(default)]
    pub size: Option<String>,
    /// Frames per second (default 30).
    #[serde(default)]
    pub fps: Option<u32>,
    /// Palette: override built-in names (g o w gr b line bg) or add your own, e.g. `purple: "#A06BFF"`.
    #[serde(default)]
    pub colors: IndexMap<String, String>,
    #[serde(default)]
    pub background: Option<BackgroundDef>,
    #[serde(default)]
    pub fonts: Option<FontsDef>,
    /// Color theme for every `code` of this file (default tokyonight-night), e.g. `code_theme: dracula`.
    #[serde(default)]
    pub code_theme: Option<CodeTheme>,
    /// Variables usable in any number field as `$name` (values can be expressions too).
    #[serde(default)]
    pub vars: IndexMap<String, Num>,
    pub scenes: Vec<SceneDef>,
}
