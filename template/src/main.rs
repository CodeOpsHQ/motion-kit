// SPDX-License-Identifier: MIT
//! CodeOps HQ motion: render scene files (YAML / TOML / RON) to video or PNG. No browser needed.
//!
//!   motion render podman.yaml out                    -> every scene, MP4
//!   motion render podman.yaml out 05_,15_ --4k       -> two scenes at double resolution
//!   motion render podman.yaml out 05_ --transparent  -> overlay without background (ProRes 4444 .mov)
//!   motion still  podman.yaml stills 15_ --at 6      -> PNG at t = 6 s
//!   motion watch  podman.yaml 15_ --at 6             -> re-render that PNG every time the file is saved
mod background;
mod fonts;
mod helpers;
mod mp4mux;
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

#[derive(Parser)]
#[command(name = "motion", version, about = "Render CodeOps HQ motion graphics from scene files (YAML, TOML or RON)")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
    /// Worker threads (default: all cores).
    #[arg(long, short = 'j', global = true)]
    jobs: Option<usize>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Render scenes to video (or PNG frames).
    Render(RenderArgs),
    /// Render one PNG per scene (end state, or the moment given by --at).
    Still(StillArgs),
    /// Re-render PNG previews every time the scene file is saved (Ctrl+C to stop).
    Watch(WatchArgs),
    /// List the scenes in a file with their lengths.
    List { file: PathBuf },
    /// Validate a scene file without rendering.
    Check { file: PathBuf },
    /// Print the JSON Schema for scene files (for editor autocomplete and checking).
    Schema,
}

#[derive(Args, Clone)]
struct Size {
    /// Resolution multiplier: 2 renders a 1920x1080 file at 3840x2160.
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..=4))]
    scale: u32,
    /// Same as `--scale 2`.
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
    /// Output directory.
    out_dir: PathBuf,
    /// Scene name prefixes, comma-separated (e.g. `05_,15_`), or `all`.
    #[arg(default_value = "all")]
    scenes: String,
    #[command(flatten)]
    size: Size,
    /// Output format (default: mp4, or mov with --transparent).
    #[arg(long, value_enum)]
    format: Option<Format>,
    /// No background (base, grid, glow): keeps alpha, for overlays in your editor.
    #[arg(long)]
    transparent: bool,
    /// H.264 encoder for MP4 output.
    #[arg(long, value_enum, default_value = "auto")]
    encoder: output::Encoder,
    /// Re-render scenes even if the output already exists.
    #[arg(long, short = 'f')]
    force: bool,
}

#[derive(Args)]
struct StillArgs {
    /// Scene file (.yaml, .yml, .toml or .ron).
    file: PathBuf,
    /// Output directory.
    out_dir: PathBuf,
    /// Scene name prefixes, comma-separated, or `all`.
    #[arg(default_value = "all")]
    scenes: String,
    #[command(flatten)]
    size: Size,
    /// Time in seconds to capture (default: the end of each scene).
    #[arg(long)]
    at: Option<f32>,
    /// No background: transparent PNG.
    #[arg(long)]
    transparent: bool,
}

#[derive(Args)]
struct WatchArgs {
    /// Scene file (.yaml, .yml, .toml or .ron).
    file: PathBuf,
    /// Scene name prefixes, comma-separated, or `all`.
    #[arg(default_value = "all")]
    scenes: String,
    /// Time in seconds to capture (default: the end of each scene).
    #[arg(long)]
    at: Option<f32>,
    /// Output directory for the preview PNGs.
    #[arg(long, short = 'o', default_value = "preview")]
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

fn render(a: RenderArgs) -> Result<()> {
    let t_all = Instant::now();
    let format = a.format.unwrap_or(if a.transparent { Format::Mov } else { Format::Mp4 });
    if a.transparent && !format.alpha() {
        bail!("{format:?} can't store transparency; use --format mov, webm or png");
    }
    let has_ffmpeg = format != Format::Png && output::ffmpeg_available();
    let builtin = match (format, a.encoder) {
        (Format::Png, _) => false,
        (Format::Mp4, output::Encoder::X264) => {
            if !output::BUILTIN_X264 {
                bail!("this build has no built-in encoder (built without the builtin-x264 feature)");
            }
            true
        }
        (Format::Mp4, output::Encoder::Auto) if !has_ffmpeg => {
            if !output::BUILTIN_X264 {
                bail!("ffmpeg was not found on PATH and this build has no built-in encoder; install ffmpeg, or use --format png");
            }
            true
        }
        (Format::Mov | Format::Webm, output::Encoder::X264) => bail!("--encoder x264 only writes mp4; {format:?} needs ffmpeg"),
        _ => {
            if !has_ffmpeg {
                bail!("ffmpeg was not found on PATH; install it{}", if format == Format::Mp4 { "" } else { ", or use --format png (mov/webm need ffmpeg)" });
            }
            false
        }
    };
    if builtin {
        println!("encoding with the built-in x264");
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
        output::render_scene(&job.bg, &built, frames, fps, size, job.scale, format, builtin, &a.out_dir, &sc.name)?;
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
