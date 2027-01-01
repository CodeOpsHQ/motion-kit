// SPDX-License-Identifier: MIT
//! Syntax colors for the `code` element: the 200+ languages and the themes of `bat` (crates syntect
//! and two-face), and from `assets/syntax/` the tokyonight theme and rules for config files the
//! collection doesn't know. It never fails: what it doesn't know stays plain.
use crate::paint::{Rgba, rgba};
use crate::scenefile::model::CodeTheme;
use std::io::Cursor;
use std::path::Path;
use std::sync::LazyLock;
use syntect::easy::HighlightLines;
use syntect::highlighting::{Color, Theme, ThemeSet};
use syntect::parsing::{SyntaxDefinition, SyntaxReference, SyntaxSet, SyntaxSetBuilder};
use two_face::theme::{EmbeddedLazyThemeSet, EmbeddedThemeName as Name};

static KNOWN: LazyLock<SyntaxSet> = LazyLock::new(two_face::syntax::extra_newlines);
static OURS: LazyLock<SyntaxSet> = LazyLock::new(|| {
    let mut set = SyntaxSetBuilder::new();
    set.add(SyntaxDefinition::load_from_str(include_str!("../assets/syntax/commands.sublime-syntax"), true, None).expect("our own rules"));
    set.build()
});
static THEMES: LazyLock<EmbeddedLazyThemeSet> = LazyLock::new(two_face::theme::extra);
static TOKYONIGHT: LazyLock<Theme> =
    LazyLock::new(|| ThemeSet::load_from_reader(&mut Cursor::new(include_bytes!("../assets/syntax/tokyonight_night.tmTheme"))).expect("the tokyonight theme"));

fn theme(t: CodeTheme) -> &'static Theme {
    THEMES.get(match t {
        CodeTheme::TokyonightNight => return &TOKYONIGHT,
        CodeTheme::CatppuccinMocha => Name::CatppuccinMocha,
        CodeTheme::CatppuccinMacchiato => Name::CatppuccinMacchiato,
        CodeTheme::CatppuccinFrappe => Name::CatppuccinFrappe,
        CodeTheme::CatppuccinLatte => Name::CatppuccinLatte,
        CodeTheme::Dracula => Name::Dracula,
        CodeTheme::GruvboxDark => Name::GruvboxDark,
        CodeTheme::GruvboxLight => Name::GruvboxLight,
        CodeTheme::Nord => Name::Nord,
        CodeTheme::OneDark => Name::TwoDark,
        CodeTheme::OneLight => Name::OneHalfLight,
        CodeTheme::Monokai => Name::MonokaiExtended,
        CodeTheme::SolarizedDark => Name::SolarizedDark,
        CodeTheme::SolarizedLight => Name::SolarizedLight,
        CodeTheme::GithubLight => Name::Github,
    })
}

fn color(c: Color) -> Rgba {
    rgba(c.r, c.g, c.b, c.a as f32 / 255.0)
}

/// The background and the plain text of a theme.
pub fn window(t: CodeTheme) -> (Rgba, Rgba) {
    let s = &theme(t).settings;
    (color(s.background.unwrap_or(Color::BLACK)), color(s.foreground.unwrap_or(Color::WHITE)))
}

/// The rules for one language.
#[derive(Clone, Copy)]
pub struct Lang(&'static SyntaxReference, &'static SyntaxSet);

impl Lang {
    fn plain() -> Lang {
        Lang(KNOWN.find_syntax_plain_text(), &KNOWN)
    }

    /// From a file ending or the name of a language: `rs`, `rust`, `container`.
    pub fn named(name: &str) -> Option<Lang> {
        let name = match name.to_ascii_lowercase().as_str() {
            // systemd units and Quadlets
            "container" | "volume" | "network" | "pod" | "kube" | "build" | "image" | "service" | "timer" | "socket" | "target" | "mount" | "automount" | "path" | "slice" | "dunstrc" => "ini",
            "conf" | "config" | "ghostty" | "kdl" | "tmux" => return Some(Lang(&OURS.syntaxes()[0], &OURS)),
            // its `RUN` lines are colored like a script
            "dockerfile" | "containerfile" => "Dockerfile (with bash)",
            "zshrc" | "zshenv" | "zprofile" | "bashrc" | "bash_profile" | "profile" | "pkgbuild" | "shell" => "sh",
            "jsonc" | "json5" => "json",
            "text" => "txt",
            _ => name,
        };
        KNOWN.find_syntax_by_token(name).map(|s| Lang(s, &KNOWN))
    }

    /// From the name of a file, or its first line (`#!/usr/bin/env python3`).
    pub fn of_file(path: &Path, src: &str) -> Lang {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let start = name.trim_start_matches('.').split('.').next().unwrap_or("").to_ascii_lowercase();
        if matches!(start.as_str(), "dockerfile" | "containerfile" | "env") {
            return Lang::named(if start == "env" { ".env" } else { "dockerfile" }).unwrap_or_else(Lang::plain);
        }
        // whole names first: nginx.conf, CMakeLists.txt, .bashrc
        (KNOWN.find_syntax_by_extension(name).map(|s| Lang(s, &KNOWN)))
            .or_else(|| Lang::named(name.rsplit('.').next()?))
            .or_else(|| KNOWN.find_syntax_by_first_line(src.lines().next()?).map(|s| Lang(s, &KNOWN)))
            .unwrap_or_else(Lang::plain)
    }

    /// Every name `named` knows, for a hint when one is wrong.
    pub fn names() -> Vec<String> {
        let all = KNOWN.syntaxes().iter().filter(|s| !s.hidden);
        all.flat_map(|s| s.file_extensions.iter().cloned().chain([s.name.to_lowercase()])).chain(["conf".into(), "container".into()]).collect()
    }
}

/// The lines of `src`, every letter with its color.
pub fn highlight(src: &str, lang: Lang, t: CodeTheme) -> Vec<Vec<(char, Rgba)>> {
    let plain = window(t).1;
    let mut rules = HighlightLines::new(lang.0, theme(t));
    src.split('\n')
        .map(|line| {
            let whole = format!("{line}\n");
            let parts = rules.highlight_line(&whole, lang.1);
            let mut out: Vec<(char, Rgba)> = match &parts {
                Ok(parts) => parts.iter().flat_map(|(style, text)| text.chars().map(|c| (c, color(style.foreground)))).collect(),
                Err(_) => whole.chars().map(|c| (c, plain)).collect(),
            };
            out.pop(); // the line break
            out
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::hex;
    use CodeTheme::TokyonightNight as Night;

    const COMMENT: u32 = 0x565F89;
    const STRING: u32 = 0x9ECE6A;
    /// Commands and sections, and the keys of config files.
    const BLUE: u32 = 0x7AA2F7;
    const KEY: u32 = 0x73DACA;
    const NUMBER: u32 = 0xFF9E64;
    const TEXT: u32 = 0xC0CAF5;

    /// The color of the first letter of `part` in `src`.
    fn color_of(file: &str, src: &str, part: &str) -> Rgba {
        let lines = highlight(src, Lang::of_file(Path::new(file), src), Night);
        let (n, line) = src.lines().enumerate().find(|(_, l)| l.contains(part)).unwrap();
        lines[n][line[..line.find(part).unwrap()].chars().count()].1
    }

    #[test]
    fn files_get_the_official_colors() {
        let mut wrong = vec![];
        for (file, src, parts) in [
            ("web.container", "# web\n[Container]\nImage=nginx\n", &[("# web", COMMENT), ("Container", BLUE), ("Image", KEY), ("nginx", STRING)][..]),
            ("Cargo.toml", "# deps\nname = \"x\"\nn = 12\n", &[("# deps", COMMENT), ("name", KEY), ("\"x", STRING), ("12", NUMBER)]),
            ("compose.yaml", "# all\nweb:\n  tty: true\n  name: \"x\"\n", &[("# all", COMMENT), ("web", KEY), ("true", NUMBER), ("name", KEY), ("x", STRING)]),
            ("app.json", "{\n  \"a\": [{ \"b\": {\n \"c\": \"x\", \"n\": 12 } }]\n}\n", &[("\"a", KEY), ("a", KEY), ("b", KEY), ("c", KEY), ("\"x", STRING), ("12", NUMBER)]),
            ("up.sh", "# go\npodman ps 'x'\necho \"x\"\n", &[("# go", COMMENT), ("podman", BLUE), ("ps", TEXT), ("'x", STRING), ("\"x", STRING)]),
            (".zshrc", "# go\neval 'x'\n", &[("# go", COMMENT), ("'x", STRING)]),
            ("init.lua", "-- go\nlocal a = \"x\"\n", &[("-- go", COMMENT), ("\"x", STRING)]),
            ("main.rs", "// go\nlet a = \"x\"; // 1\n", &[("// go", COMMENT), ("\"x", STRING), ("// 1", COMMENT)]),
            ("tmux.conf", "# go\nset -g a \"x\" # b\nbind '\"' split\nset -g n 12\nset -g c #ff0000\n", &[("# go", COMMENT), ("set", BLUE), ("\"x", STRING), ("# b", COMMENT), ("bind", BLUE), ("12", NUMBER)]),
            ("Containerfile", "# go\nFROM a\nRUN echo \"x\"\n", &[("# go", COMMENT), ("echo", 0x2AC3DE), ("\"x", STRING)]),
        ] {
            for (part, want) in parts {
                let got = color_of(file, src, part);
                if got != hex(*want) { wrong.push(format!("{file}: {part} is {got:?}")); }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        // a quote without an end, and a `#` inside a word, don't color the rest
        assert_eq!(color_of("tmux.conf", "bind \" split\nset x\n", "set"), hex(BLUE));
        assert_ne!(color_of("tmux.conf", "set a#b c\n", "c"), hex(COMMENT));
    }

    #[test]
    fn license_file_is_current() {
        let text = |s: &str| s.replace('\r', "");
        let now = text(&two_face::acknowledgement::listing().to_md());
        // not assert_eq: it would print 400 kB
        assert!(now == text(include_str!("../licenses/syntaxes-and-themes.md")), "two-face has other license texts now: write them to licenses/syntaxes-and-themes.md");
    }

    #[test]
    fn languages_are_found() {
        for (file, src, want) in [
            ("a/web.container", "", "INI"),
            ("x.service", "", "INI"),
            ("/x/.zshrc", "", "Bourne Again Shell (bash)"),
            (".env.example", "", "DotENV"),
            ("Containerfile", "", "Dockerfile (with bash)"),
            ("Dockerfile.dev", "", "Dockerfile (with bash)"),
            ("nginx.conf", "", "nginx"),
            ("tmux.conf", "", "Commands"),
            ("config", "", "Commands"),
            ("home.blade.php", "", "PHP"),
            ("run", "#!/usr/bin/env python3", "Python"),
            ("notes", "hi", "Plain Text"),
            ("", "", "Plain Text"),
        ] {
            assert_eq!(Lang::of_file(Path::new(file), src).0.name, want, "{file}");
        }
        for (name, want) in [("rust", "Rust"), ("rs", "Rust"), ("container", "INI"), ("text", "Plain Text"), ("python", "Python"), ("sh", "Bourne Again Shell (bash)"), ("YAML", "YAML")] {
            assert_eq!(Lang::named(name).unwrap().0.name, want);
        }
        assert!(Lang::named("rusty").is_none());
        assert!(Lang::names().iter().any(|n| n == "rust"));
    }

    #[test]
    fn every_file_keeps_its_letters() {
        // whatever the text is, no letter gets lost and nothing panics
        let nasty = ["", "\n\n", "\"", "'", "$", "${", "<<", "a: |", "[", "=", "\\", "--[[", "r#\"", "/*", "#", "- - -", "é → ✓\n\tü = 'ß", "cat <<EOF\nx"];
        for lang in ["txt", "ini", "conf", "toml", "yaml", "json", "sh", "lua", "rust", "php", "dockerfile", "python"] {
            for src in nasty.iter().map(|s| s.to_string()).chain([nasty.join("\n"), nasty.join(" ")]) {
                let back: Vec<String> = highlight(&src, Lang::named(lang).unwrap(), Night).iter().map(|l| l.iter().map(|c| c.0).collect()).collect();
                assert_eq!(back.join("\n"), src, "{lang}");
            }
        }
    }

    #[test]
    fn every_theme_can_be_read() {
        let light = |c: Rgba| c.r as u32 + c.g as u32 + c.b as u32 > 384;
        use CodeTheme::*;
        for t in [TokyonightNight, CatppuccinMocha, CatppuccinMacchiato, CatppuccinFrappe, Dracula, GruvboxDark, Nord, OneDark, Monokai, SolarizedDark] {
            assert!(!light(window(t).0) && light(window(t).1), "{t:?} {:?}", window(t));
        }
        for t in [CatppuccinLatte, GruvboxLight, OneLight, SolarizedLight, GithubLight] {
            assert!(light(window(t).0) && !light(window(t).1), "{t:?} {:?}", window(t));
        }
        assert_eq!(window(Night), (hex(0x1A1B26), hex(0xC0CAF5)));
        // the colors are really different ones, also in the themes of the collection
        for t in [CatppuccinMocha, Dracula, GruvboxDark, Nord, OneDark, GithubLight] {
            let line = &highlight("let a = \"x\"; // b", Lang::named("rs").unwrap(), t)[0];
            assert!(line[0].1 != line[8].1 && line[8].1 != line[13].1, "{t:?}");
        }
    }
}
