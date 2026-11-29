//! CodeOps HQ motion: render scene files (YAML / TOML / RON) to MP4 or PNG. No browser needed.
//!
//!   motion render podman.yaml out              -> every scene, 1920x1080 MP4
//!   motion render podman.yaml out 05_,15_ --4k -> two scenes at double resolution
//!   motion still  podman.yaml stills           -> one PNG per scene (end state)
//!   motion still  podman.yaml stills 15_ --at 6 -> PNG at t = 6 s
//!   motion list   podman.yaml                  -> scene names and lengths
//!   motion check  podman.yaml                  -> validate only
mod background;
mod fonts;
mod helpers;
mod paint;
mod scene;
mod scenefile;
mod text;
mod theme;

use anyhow::{Context, Result, bail};
use background::Background;
use clap::{Args, Parser, Subcommand};
use rayon::prelude::*;
use scene::{Built, Scene};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Instant;
use tiny_skia::Pixmap;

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
    /// Render scenes to video.
    Render(RenderArgs),
    /// Render one PNG per scene (end state, or the moment given by --at).
    Still(StillArgs),
    /// List the scenes in a file with their lengths.
    List { file: PathBuf },
    /// Validate a scene file without rendering.
    Check { file: PathBuf },
    /// Print the JSON Schema for scene files (for editor autocomplete and checking).
    Schema,
}

#[derive(Args)]
struct Common {
    /// Scene file (.yaml, .yml, .toml or .ron).
    file: PathBuf,
    /// Output directory.
    out_dir: PathBuf,
    /// Scene name prefixes, comma-separated (e.g. `05_,15_`), or `all`.
    #[arg(default_value = "all")]
    scenes: String,
    /// Resolution multiplier: 2 renders 1920x1080 scenes at 3840x2160.
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..=4))]
    scale: u32,
    /// Same as `--scale 2`.
    #[arg(long = "4k")]
    four_k: bool,
}

#[derive(Args)]
struct RenderArgs {
    #[command(flatten)]
    common: Common,
}

#[derive(Args)]
struct StillArgs {
    #[command(flatten)]
    common: Common,
    /// Time in seconds to capture (default: the end of each scene).
    #[arg(long)]
    at: Option<f32>,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    if let Some(j) = cli.jobs {
        rayon::ThreadPoolBuilder::new().num_threads(j).build_global()?;
    }
    match cli.cmd {
        Cmd::Schema => {
            let schema = schemars::schema_for!(scenefile::model::SceneFile);
            println!("{}", serde_json::to_string_pretty(&schema)?);
            Ok(())
        }
        Cmd::Check { file } => {
            fonts::init()?;
            let l = scenefile::load(&file)?;
            println!("{}: ok, {} scenes, {}x{} @ {} fps", file.display(), l.scenes.len(), l.width, l.height, l.fps);
            Ok(())
        }
        Cmd::List { file } => {
            fonts::init()?;
            let l = scenefile::load(&file)?;
            for s in &l.scenes {
                println!("{:<34} {:>5.1} s", s.name, s.dur);
            }
            Ok(())
        }
        Cmd::Still(a) => still(&a.common, a.at),
        Cmd::Render(a) => render(&a.common),
    }
}

struct Job {
    loaded: scenefile::Loaded,
    scale: u32,
    bg: Background,
}

fn prepare(c: &Common) -> Result<(Job, Vec<usize>)> {
    fonts::init()?;
    let scale = if c.four_k { 2 } else { c.scale };
    text::set_scale(scale as f32);
    let loaded = scenefile::load(&c.file)?;
    let filter: Option<Vec<&str>> = (c.scenes != "all").then(|| c.scenes.split(',').map(str::trim).filter(|s| !s.is_empty()).collect());
    let sel: Vec<usize> = (0..loaded.scenes.len()).filter(|&i| filter.as_ref().is_none_or(|f| f.iter().any(|p| loaded.scenes[i].name.starts_with(p)))).collect();
    if sel.is_empty() {
        let names: Vec<&str> = loaded.scenes.iter().map(|s| s.name.as_str()).collect();
        bail!("no scene matches {:?}; scenes in {}: {}", c.scenes, c.file.display(), names.join(", "));
    }
    std::fs::create_dir_all(&c.out_dir).with_context(|| format!("creating {}", c.out_dir.display()))?;
    let bg = Background::new(scale as f32, loaded.width as f32, loaded.height as f32, &loaded.bg);
    Ok((Job { loaded, scale, bg }, sel))
}

fn still(c: &Common, at: Option<f32>) -> Result<()> {
    let t_all = Instant::now();
    let (job, sel) = prepare(c)?;
    let s = job.scale as f32;
    sel.par_iter().try_for_each(|&i| -> Result<()> {
        let sc = &job.loaded.scenes[i];
        let built = Built::new(&sc.els, s);
        let mut frame = job.bg.new_frame();
        let t = at.unwrap_or(sc.dur - 0.05).max(0.0);
        draw(&job.bg, &built, &mut frame, t);
        save_png(&frame, &c.out_dir.join(format!("{}.png", sc.name)))?;
        println!("still {}", sc.name);
        Ok(())
    })?;
    println!("done in {:.1} s", t_all.elapsed().as_secs_f32());
    Ok(())
}

fn render(c: &Common) -> Result<()> {
    let t_all = Instant::now();
    let (job, sel) = prepare(c)?;
    let fps = job.loaded.fps;
    for i in sel {
        let sc: &Scene = &job.loaded.scenes[i];
        let fin = c.out_dir.join(format!("{}.mp4", sc.name));
        if fin.exists() {
            println!("skip (exists) {}", sc.name);
            continue;
        }
        let t0 = Instant::now();
        let built = Built::new(&sc.els, job.scale as f32);
        let frames = (sc.dur * fps as f32).round() as u32;
        let size = (job.loaded.width * job.scale, job.loaded.height * job.scale);
        render_video(&job.bg, &built, frames, fps, size, job.scale, &c.out_dir, &sc.name)?;
        println!("{}: {} frames in {:.1} s", sc.name, frames, t0.elapsed().as_secs_f32());
    }
    println!("done in {:.1} s", t_all.elapsed().as_secs_f32());
    Ok(())
}

/// PNG with fast compression (the default level is ~10x slower for little gain).
fn save_png(frame: &Pixmap, path: &Path) -> Result<()> {
    let f = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut enc = png::Encoder::new(f, frame.width(), frame.height());
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::Fast);
    // opaque pixels: premultiplied == straight alpha
    enc.write_header()?.write_image_data(frame.data())?;
    Ok(())
}

fn draw(bg: &Background, built: &Built, frame: &mut Pixmap, t: f32) {
    bg.draw(frame, t);
    built.render(frame, t);
}

/// RGBA (opaque) -> planar YUV 4:2:0, BT.601 limited range: the same conversion ffmpeg applied
/// in the old Chrome pipeline, so colors match earlier videos.
fn rgba_to_yuv420(fr: &Pixmap, out: &mut [u8]) {
    let (w, h) = (fr.width() as usize, fr.height() as usize);
    let px = fr.data();
    let (y_plane, uv) = out.split_at_mut(w * h);
    let (u_plane, v_plane) = uv.split_at_mut((w / 2) * (h / 2));
    for (i, yv) in y_plane.iter_mut().enumerate() {
        let (r, g, b) = (px[i * 4] as i32, px[i * 4 + 1] as i32, px[i * 4 + 2] as i32);
        *yv = (((66 * r + 129 * g + 25 * b + 128) >> 8) + 16) as u8;
    }
    let cw = w / 2;
    for cy in 0..h / 2 {
        for cx in 0..cw {
            let (mut r, mut g, mut b) = (0i32, 0i32, 0i32);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let i = ((cy * 2 + dy) * w + cx * 2 + dx) * 4;
                r += px[i] as i32;
                g += px[i + 1] as i32;
                b += px[i + 2] as i32;
            }
            let (r, g, b) = ((r + 2) / 4, (g + 2) / 4, (b + 2) / 4);
            u_plane[cy * cw + cx] = (((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128) as u8;
            v_plane[cy * cw + cx] = (((112 * r - 94 * g - 18 * b + 128) >> 8) + 128) as u8;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_video(bg: &Background, built: &Built, frames: u32, fps: u32, (w, h): (u32, u32), scale: u32, dir: &Path, name: &str) -> Result<()> {
    let tmp = dir.join(format!("{name}.part.mp4"));
    let crf = if scale >= 2 { "17" } else { "18" };
    let mut ff = Command::new("ffmpeg")
        .args(["-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "yuv420p", "-s", &format!("{w}x{h}"), "-framerate", &fps.to_string(), "-i", "-"])
        .args(["-c:v", "libx264", "-preset", "veryfast", "-crf", crf, "-pix_fmt", "yuv420p", "-r", &fps.to_string(), "-movflags", "+faststart"])
        // Tag the stream as BT.601 limited range (what the pixels are, and what the old Chrome
        // renders were tagged with). Untagged HD video is shown as BT.709, shifting the colors.
        .args(["-colorspace", "bt470bg", "-color_range", "tv"])
        .arg(&tmp)
        .stdin(Stdio::piped())
        .spawn()
        .context("starting ffmpeg (is it installed and on PATH?)")?;
    let mut stdin = ff.stdin.take().unwrap();

    // Render batches of frames in parallel (and convert them to YUV in parallel, which ffmpeg
    // would otherwise do on one thread); a writer thread streams finished batches to ffmpeg
    // while the next batch renders.
    let batch = (rayon::current_num_threads() * 2).max(2);
    type Buf = (Pixmap, Vec<u8>);
    let (to_writer, writer_rx) = mpsc::sync_channel::<(Vec<Buf>, usize)>(1);
    let (to_render, free_rx) = mpsc::channel::<Vec<Buf>>();
    let write_result = std::thread::scope(|sc| -> Result<()> {
        let writer = sc.spawn(move || -> std::io::Result<()> {
            for (bufs, n) in writer_rx {
                for (_, yuv) in &bufs[..n] {
                    stdin.write_all(yuv)?;
                }
                let _ = to_render.send(bufs);
            }
            Ok(())
        });
        let yuv_len = (w * h + 2 * (w / 2) * (h / 2)) as usize;
        let mut pool: Vec<Vec<Buf>> = (0..2).map(|_| (0..batch).map(|_| (bg.new_frame(), vec![0u8; yuv_len])).collect()).collect();
        let mut start = 0;
        while start < frames {
            let mut bufs = match pool.pop() {
                Some(b) => b,
                None => match free_rx.recv() {
                    Ok(b) => b,
                    Err(_) => break, // writer died; its error is reported below
                },
            };
            let n = (frames - start).min(batch as u32) as usize;
            bufs[..n].par_iter_mut().enumerate().for_each(|(j, (fr, yuv))| {
                draw(bg, built, fr, (start + j as u32) as f32 / fps as f32);
                rgba_to_yuv420(fr, yuv);
            });
            if to_writer.send((bufs, n)).is_err() {
                break;
            }
            start += n as u32;
        }
        drop(to_writer);
        writer.join().unwrap().context("writing frames to ffmpeg")
    });
    let status = ff.wait()?;
    write_result?;
    if !status.success() {
        bail!("ffmpeg failed for {name}");
    }
    std::fs::rename(&tmp, dir.join(format!("{name}.mp4")))?;
    Ok(())
}
