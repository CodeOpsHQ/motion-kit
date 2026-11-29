// SPDX-License-Identifier: MIT
//! CodeOps HQ motion: render scene files (YAML / TOML / RON) to video or PNG. No browser needed.
//!
//!   motion render podman.yaml out                    -> every scene, MP4
//!   motion render podman.yaml out 05_,15_ --4k       -> two scenes at double resolution
//!   motion render podman.yaml out 05_ --transparent  -> overlay without background (ProRes 4444 .mov)
//!   motion still  podman.yaml stills 15_ --at 6      -> PNG at t = 6 s
//!   motion watch  podman.yaml 15_ --at 6             -> re-render that PNG every time the file is saved
mod background;
mod elements;
mod fonts;
mod helpers;
mod mp4mux;
#[cfg(feature = "builtin-openh264")]
mod openh264;
mod output;
mod paint;
mod scene;
mod scenefile;
mod text;
mod theme;
#[cfg(x264)]
mod x264;

use anyhow::{Context, Result, bail};
use background::{Background, Base};
use clap::{Args, Parser, Subcommand};
use output::Format;
use rayon::prelude::*;
use scene::Built;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// `motion --version`: the version plus the H.264 encoders compiled into this binary.
#[cfg(all(x264, feature = "builtin-openh264"))]
const VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), " (built-in encoders: x264, openh264)");
#[cfg(all(x264, not(feature = "builtin-openh264")))]
const VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), " (built-in encoders: x264)");
#[cfg(all(not(x264), feature = "builtin-openh264"))]
const VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), " (built-in encoders: openh264)");
#[cfg(all(not(x264), not(feature = "builtin-openh264")))]
const VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), " (no built-in encoder: MP4 needs ffmpeg)");

const ABOUT: &str = "Render CodeOps HQ motion graphics from scene files (YAML, TOML or RON)";

const LONG_ABOUT: &str = "\
Render CodeOps HQ motion graphics from scene files (YAML, TOML or RON).

A scene file describes one video: a list of scenes, each with a length and a list of elements
(titles, text, diagram boxes, arrows, code boxes, icons, ...) that appear at given times. motion
renders every scene to its own clip: MP4, transparent MOV/WebM overlays, PNG frames or stills.
Fonts and H.264 encoders are built in; no browser, Node or recompiling is needed.";

const AFTER_LONG_HELP: &str = "\
QUICK START:
  motion check  video.yaml                    validate the file (errors show line + suggestion)
  motion list   video.yaml                    scenes and their lengths
  motion watch  video.yaml 05_ --at 6         live PNG preview while you edit
  motion render video.yaml out                every scene -> out/<scene>.mp4 (1920x1080)
  motion render video.yaml out 05_,15_ --4k   two scenes at 3840x2160
  motion render video.yaml out --transparent  overlays with alpha (ProRes 4444 .mov)
  motion elements node                        fields of one element

SCENE FILES:
  The extension picks the syntax: .yaml/.yml, .toml or .ron (same structure in all three).
  Scenes are selected by name prefix: `05_` matches `05_ch1_who-runs-containers`.
  Any number can be an expression with variables: x: \"$x0 + $w / 2\".

ENCODERS (MP4):
  auto (default) uses ffmpeg if it is installed, otherwise the built-in x264, otherwise the
  built-in OpenH264. MOV and WebM always need ffmpeg. See `motion render --help`.

MORE:
  Scene guide:  template/SCENE_GUIDE.md (every element and option)
  Docs:         https://github.com/CodeOpsHQ/motion-kit/tree/main/docs
  Schema:       motion schema > scene.schema.json (editor autocomplete)";

const RENDER_LONG_ABOUT: &str = "\
Render scenes to video files, one file per scene, named after the scene.

Existing outputs are skipped (use --force to redo them). Files are written under a temporary
`.part` name and renamed when finished, so an interrupted render never leaves a broken file.";

const RENDER_HELP: &str = "\
FORMATS:
  mp4    H.264, yuv420p, BT.601 limited range (default)
  mov    ProRes 4444 with alpha (default with --transparent; needs ffmpeg)
  webm   VP9 with alpha (needs ffmpeg)
  png    numbered PNG frames in out/<scene>/ (with alpha when --transparent)

ENCODERS (--encoder, MP4 only):
  auto      ffmpeg if installed, else built-in x264, else built-in OpenH264
  ffmpeg    external ffmpeg + libx264, High profile
  x264      built into motion, High profile (GPL-2.0)
  openh264  built into motion, Constrained Baseline (BSD-2-Clause, Cisco); max 3840x2160

EXAMPLES:
  motion render scenes/podman.yaml out
  motion render scenes/podman.yaml out 05_,15_ --4k
  motion render scenes/podman.yaml out 05_ --transparent
  motion render scenes/podman.yaml out 05_ --format webm --transparent
  motion render scenes/podman.yaml out 05_ --format png
  motion render scenes/podman.yaml out --encoder openh264 --force -j 4";

const STILL_HELP: &str = "\
EXAMPLES:
  motion still scenes/podman.yaml stills                 end state of every scene
  motion still scenes/podman.yaml stills 15_ --at 6      15_... at t = 6 s
  motion still scenes/podman.yaml stills 15_ --4k        3840x2160
  motion still scenes/podman.yaml stills 15_ --transparent";

const WATCH_LONG_ABOUT: &str = "\
Watch a scene file and re-render PNG previews of the selected scenes every time it is saved.

Open the PNG in an image viewer that reloads changed files. Errors in the file are printed and
watching continues, so you can fix them and save again.";

const WATCH_HELP: &str = "\
EXAMPLES:
  motion watch scenes/podman.yaml 15_ --at 6             preview/15_....png at t = 6 s
  motion watch video.yaml 05_,06_ -o /tmp/preview        several scenes, other folder
  motion watch video.yaml 05_ --scale 2                  4K preview";

const CHECK_LONG_ABOUT: &str = "\
Parse and validate a scene file without rendering anything.

Mistakes are reported with the file, line and column, and a suggestion where one fits:
  unknown field `colr`, expected one of ... (did you mean `color`?)";

const ELEMENTS_HELP: &str = "\
EXAMPLES:
  motion elements           every element with a one-line description
  motion elements node      all fields of `node`, with types and descriptions";

const SCHEMA_HELP: &str = "\
EXAMPLE:
  motion schema > scene.schema.json
  then, first line of a YAML file:  # yaml-language-server: $schema=scene.schema.json
        first line of a TOML file:  #:schema scene.schema.json";

#[derive(Parser)]
#[command(name = "motion", version = VERSION, about = ABOUT, long_about = LONG_ABOUT, after_long_help = AFTER_LONG_HELP)]
#[command(after_help = "Run `motion --help` for examples, or `motion help <command>` for one command.")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
    /// Worker threads for rendering (default: all CPU cores).
    #[arg(long, short = 'j', global = true, value_name = "N")]
    jobs: Option<usize>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Render scenes to video (MP4, MOV, WebM) or PNG frame sequences.
    #[command(long_about = RENDER_LONG_ABOUT, after_long_help = RENDER_HELP)]
    Render(RenderArgs),
    /// Render one PNG per scene (its end state, or the moment given by --at).
    #[command(after_long_help = STILL_HELP)]
    Still(StillArgs),
    /// Re-render PNG previews every time the scene file is saved (Ctrl+C to stop).
    #[command(long_about = WATCH_LONG_ABOUT, after_long_help = WATCH_HELP)]
    Watch(WatchArgs),
    /// List the scenes in a file with their lengths and the total.
    #[command(after_long_help = "EXAMPLE:\n  motion list scenes/podman.yaml")]
    List {
        /// Scene file (.yaml, .yml, .toml or .ron).
        file: PathBuf,
    },
    /// Validate a scene file without rendering.
    #[command(long_about = CHECK_LONG_ABOUT, after_long_help = "EXAMPLE:\n  motion check scenes/podman.yaml")]
    Check {
        /// Scene file (.yaml, .yml, .toml or .ron).
        file: PathBuf,
    },
    /// Show the elements a scene can use, or the fields of one element.
    #[command(after_long_help = ELEMENTS_HELP)]
    Elements {
        /// Element name, e.g. `node` or `codebox` (omit to list all).
        name: Option<String>,
    },
    /// Print the JSON Schema for scene files (for editor autocomplete and checking).
    #[command(after_long_help = SCHEMA_HELP)]
    Schema,
}

#[derive(Args, Clone)]
struct Size {
    /// Resolution multiplier: 2 renders a 1920x1080 file at 3840x2160.
    #[arg(long, default_value_t = 1, value_name = "N", value_parser = clap::value_parser!(u32).range(1..=4))]
    scale: u32,
    /// Same as `--scale 2` (3840x2160 for a 1920x1080 file).
    #[arg(long = "4k")]
    four_k: bool,
}

impl Size {
    fn get(&self) -> u32 {
        if self.four_k { 2 } else { self.scale }
    }
}

#[derive(Args)]
struct RenderArgs {
    /// Scene file (.yaml, .yml, .toml or .ron).
    file: PathBuf,
    /// Output directory (created if missing).
    out_dir: PathBuf,
    /// Scene name prefixes, comma-separated (e.g. `05_,15_`), or `all`.
    #[arg(default_value = "all")]
    scenes: String,
    #[command(flatten)]
    size: Size,
    /// Output format [default: mp4, or mov with --transparent].
    #[arg(long, value_enum)]
    format: Option<Format>,
    /// Leave out the background (base, grid, glow) and keep alpha, for overlays in your editor.
    #[arg(long)]
    transparent: bool,
    /// H.264 encoder for MP4 output.
    #[arg(long, value_enum, default_value = "auto")]
    encoder: output::Encoder,
    /// Re-render scenes even if the output file already exists.
    #[arg(long, short = 'f')]
    force: bool,
}

#[derive(Args)]
struct StillArgs {
    /// Scene file (.yaml, .yml, .toml or .ron).
    file: PathBuf,
    /// Output directory (created if missing).
    out_dir: PathBuf,
    /// Scene name prefixes, comma-separated (e.g. `05_,15_`), or `all`.
    #[arg(default_value = "all")]
    scenes: String,
    #[command(flatten)]
    size: Size,
    /// Time in seconds to capture [default: the end of each scene].
    #[arg(long, value_name = "SECONDS")]
    at: Option<f32>,
    /// Leave out the background: transparent PNG.
    #[arg(long)]
    transparent: bool,
}

#[derive(Args)]
struct WatchArgs {
    /// Scene file (.yaml, .yml, .toml or .ron).
    file: PathBuf,
    /// Scene name prefixes, comma-separated (e.g. `05_,15_`), or `all`.
    #[arg(default_value = "all")]
    scenes: String,
    /// Time in seconds to capture [default: the end of each scene].
    #[arg(long, value_name = "SECONDS")]
    at: Option<f32>,
    /// Output directory for the preview PNGs.
    #[arg(long, short = 'o', default_value = "preview", value_name = "DIR")]
    out: PathBuf,
    #[command(flatten)]
    size: Size,
}

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    if let Some(j) = cli.jobs {
        rayon::ThreadPoolBuilder::new().num_threads(j).build_global()?;
    }
    fonts::init()?;
    match cli.cmd {
        Cmd::Elements { name } => elements::print(name.as_deref()),
        Cmd::Schema => {
            let schema = schemars::schema_for!(scenefile::model::SceneFile);
            println!("{}", serde_json::to_string_pretty(&schema)?);
            Ok(())
        }
        Cmd::Check { file } => {
            let l = scenefile::load(&file)?;
            println!("{}: ok, {} scenes, {}x{} @ {} fps", file.display(), l.scenes.len(), l.width, l.height, l.fps);
            Ok(())
        }
        Cmd::List { file } => {
            let l = scenefile::load(&file)?;
            let total: f32 = l.scenes.iter().map(|s| s.dur).sum();
            for s in &l.scenes {
                println!("{:<34} {:>5.1} s", s.name, s.dur);
            }
            println!("{:<34} {:>5.1} s  ({} scenes, {}x{} @ {} fps)", "total", total, l.scenes.len(), l.width, l.height, l.fps);
            Ok(())
        }
        Cmd::Still(a) => {
            let t0 = Instant::now();
            let job = Job::load(&a.file, &a.scenes, a.size.get(), a.transparent)?;
            job.stills(&a.out_dir, a.at, true)?;
            println!("done in {:.1} s", t0.elapsed().as_secs_f32());
            Ok(())
        }
        Cmd::Render(a) => render(a),
        Cmd::Watch(a) => watch(a),
    }
}

/// A loaded scene file, the selected scenes and a background at the output scale.
struct Job {
    loaded: scenefile::Loaded,
    sel: Vec<usize>,
    scale: u32,
    bg: Background,
}

impl Job {
    fn load(file: &Path, scenes: &str, scale: u32, transparent: bool) -> Result<Job> {
        text::set_scale(scale as f32);
        let mut loaded = scenefile::load(file)?;
        if transparent {
            loaded.bg.base = Base::None;
            loaded.bg.grid = None;
            loaded.bg.glow = None;
        }
        let filter: Option<Vec<&str>> = (scenes != "all").then(|| scenes.split(',').map(str::trim).filter(|s| !s.is_empty()).collect());
        let sel: Vec<usize> = (0..loaded.scenes.len()).filter(|&i| filter.as_ref().is_none_or(|f| f.iter().any(|p| loaded.scenes[i].name.starts_with(p)))).collect();
        if sel.is_empty() {
            let names: Vec<&str> = loaded.scenes.iter().map(|s| s.name.as_str()).collect();
            bail!("no scene matches {scenes:?}; scenes in {}: {}", file.display(), names.join(", "));
        }
        let bg = Background::new(scale as f32, loaded.width as f32, loaded.height as f32, &loaded.bg);
        Ok(Job { loaded, sel, scale, bg })
    }

    fn stills(&self, out: &Path, at: Option<f32>, verbose: bool) -> Result<()> {
        std::fs::create_dir_all(out).with_context(|| format!("creating {}", out.display()))?;
        let s = self.scale as f32;
        self.sel.par_iter().try_for_each(|&i| -> Result<()> {
            let sc = &self.loaded.scenes[i];
            let built = Built::new(&sc.els, s);
            let mut frame = self.bg.new_frame();
            let t = at.unwrap_or(sc.dur - 0.05).clamp(0.0, sc.dur);
            self.bg.draw(&mut frame, t);
            built.render(&mut frame, t);
            output::save_png(&frame, &out.join(format!("{}.png", sc.name)))?;
            if verbose {
                println!("still {}", sc.name);
            }
            Ok(())
        })
    }
}

/// Resolve `--encoder` for `format`: auto = ffmpeg if installed, else built-in x264, else OpenH264.
fn pick_codec(format: Format, enc: output::Encoder, has_ffmpeg: bool) -> Result<output::Codec> {
    use output::{Codec, Encoder as E};
    let missing = |name: &str, feature: &str| anyhow::anyhow!("this build does not include the {name} encoder (built without the {feature} feature); use --encoder ffmpeg or another built-in encoder");
    Ok(match (format, enc) {
        (Format::Png, _) => Codec::Ffmpeg,
        (Format::Mp4, E::X264) if output::BUILTIN_X264 => Codec::X264,
        (Format::Mp4, E::X264) => return Err(missing("x264", "builtin-x264")),
        (Format::Mp4, E::Openh264) if output::BUILTIN_OPENH264 => Codec::Openh264,
        (Format::Mp4, E::Openh264) => return Err(missing("OpenH264", "builtin-openh264")),
        (Format::Mp4, E::Auto) if !has_ffmpeg && output::BUILTIN_X264 => Codec::X264,
        (Format::Mp4, E::Auto) if !has_ffmpeg && output::BUILTIN_OPENH264 => Codec::Openh264,
        (Format::Mp4, E::Auto) if !has_ffmpeg => bail!("ffmpeg was not found on PATH and this build has no built-in encoder; install ffmpeg, or use --format png"),
        (Format::Mov | Format::Webm, E::X264 | E::Openh264) => bail!("--encoder {} only writes mp4; {format:?} needs ffmpeg", if enc == E::X264 { "x264" } else { "openh264" }),
        _ if !has_ffmpeg => bail!("ffmpeg was not found on PATH; install it{}", if format == Format::Mp4 { "" } else { ", or use --format png (mov/webm need ffmpeg)" }),
        _ => Codec::Ffmpeg,
    })
}

fn render(a: RenderArgs) -> Result<()> {
    let t_all = Instant::now();
    let format = a.format.unwrap_or(if a.transparent { Format::Mov } else { Format::Mp4 });
    if a.transparent && !format.alpha() {
        bail!("{format:?} can't store transparency; use --format mov, webm or png");
    }
    let has_ffmpeg = format != Format::Png && output::ffmpeg_available();
    let codec = pick_codec(format, a.encoder, has_ffmpeg)?;
    match codec {
        output::Codec::X264 => println!("encoding with the built-in x264"),
        output::Codec::Openh264 => println!("encoding with the built-in OpenH264"),
        output::Codec::Ffmpeg => {}
    }
    let job = Job::load(&a.file, &a.scenes, a.size.get(), a.transparent)?;
    std::fs::create_dir_all(&a.out_dir).with_context(|| format!("creating {}", a.out_dir.display()))?;
    let fps = job.loaded.fps;
    let size = (job.loaded.width * job.scale, job.loaded.height * job.scale);
    for &i in &job.sel {
        let sc = &job.loaded.scenes[i];
        if !a.force && output::target(&a.out_dir, &sc.name, format).exists() {
            println!("skip (exists, use --force to redo) {}", sc.name);
            continue;
        }
        let t0 = Instant::now();
        let built = Built::new(&sc.els, job.scale as f32);
        let frames = (sc.dur * fps as f32).round() as u32;
        output::render_scene(&job.bg, &built, frames, fps, size, job.scale, format, codec, &a.out_dir, &sc.name)?;
        println!("{}: {} frames in {:.1} s", sc.name, frames, t0.elapsed().as_secs_f32());
    }
    println!("done in {:.1} s", t_all.elapsed().as_secs_f32());
    Ok(())
}

fn mtime(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

fn watch(a: WatchArgs) -> Result<()> {
    println!("watching {} -> {}/ (Ctrl+C to stop)", a.file.display(), a.out.display());
    let mut last: Option<SystemTime> = None;
    loop {
        let now = mtime(&a.file);
        if now.is_some() && now != last {
            last = now;
            // editors often write in two steps; give the save a moment to finish
            std::thread::sleep(Duration::from_millis(60));
            let t0 = Instant::now();
            match Job::load(&a.file, &a.scenes, a.size.get(), false).and_then(|job| job.stills(&a.out, a.at, false).map(|_| job.sel.len())) {
                Ok(n) => println!("[{}] rendered {n} preview(s) in {:.2} s", clock(), t0.elapsed().as_secs_f32()),
                Err(e) => eprintln!("[{}] error: {e:#}", clock()),
            }
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// Local-ish wall clock HH:MM:SS (UTC; good enough to tell renders apart).
fn clock() -> String {
    let s = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    format!("{:02}:{:02}:{:02}", (s / 3600) % 24, (s / 60) % 60, s % 60)
}

#[cfg(test)]
mod tests {
    /// scene.schema.json must match the model (regenerate with `motion schema > scene.schema.json`).
    #[test]
    fn schema_file_is_current() {
        let now = serde_json::to_string_pretty(&schemars::schema_for!(crate::scenefile::model::SceneFile)).unwrap();
        // git may check the file out with CRLF line endings (Windows)
        let file = include_str!("../scene.schema.json").replace("\r\n", "\n");
        assert_eq!(now.trim(), file.trim(), "scene.schema.json is stale: run `motion schema > scene.schema.json`");
    }

    /// Every command's long help has examples, and `motion elements` works for every element.
    #[test]
    fn help_and_elements() {
        use clap::CommandFactory;
        let mut cli = super::Cli::command();
        cli.build();
        assert!(cli.render_long_help().to_string().contains("QUICK START"));
        for sub in cli.get_subcommands_mut().filter(|s| s.get_name() != "help") {
            let h = sub.render_long_help().to_string();
            assert!(h.contains("EXAMPLE"), "`motion help {}` has no examples", sub.get_name());
        }
        crate::elements::print(None).unwrap();
        for name in ["text", "label", "node", "arrow", "codebox", "box", "spinner"] {
            crate::elements::print(Some(name)).unwrap();
        }
        assert!(crate::elements::print(Some("nod")).is_err());
    }

    /// The same demo written in YAML, TOML and RON parses to the same scenes.
    #[test]
    fn three_syntaxes_agree() {
        crate::fonts::init().unwrap();
        let names = |f: &str| {
            let l = crate::scenefile::load(std::path::Path::new(f)).unwrap();
            l.scenes.iter().map(|s| (s.name.clone(), s.dur, s.els.0.len())).collect::<Vec<_>>()
        };
        let y = names("examples/demo.yaml");
        assert_eq!(y, names("examples/demo.toml"));
        assert_eq!(y, names("examples/demo.ron"));
    }
}
