//! CodeOps HQ motion template: render scenes to MP4 (via ffmpeg) or PNG stills. No browser needed.
//!
//!   motion <out_dir> [scene prefixes, comma-separated | all] [--4k] [--png-still] [--jobs N]
//!
//! Examples:
//!   motion out all                 -> every scene, 1920x1080
//!   motion out 05_,15_ --4k        -> two scenes, 3840x2160
//!   motion out BG_clean --4k       -> the seamless 16 s background loop
//!   motion stills all --png-still  -> one PNG per scene (end state) instead of video
//!   motion stills 15_ --at 6       -> PNG of one scene at t = 6 s (check an animation mid-way)
//!   motion --list                  -> print scene names
mod background;
mod fonts;
mod helpers;
mod paint;
mod scene;
mod scenes;
mod text;
mod theme;

use anyhow::{Context, Result, bail};
use background::Background;
use rayon::prelude::*;
use scene::{Built, Scene};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Instant;
use tiny_skia::Pixmap;

const FPS: u32 = 30;

struct Args {
    out_dir: PathBuf,
    filter: Option<Vec<String>>,
    scale: u32,
    still: bool,
    jobs: Option<usize>,
    list: bool,
    at: Option<f32>,
}

fn parse_args() -> Result<Args> {
    let mut pos = vec![];
    let mut a = Args { out_dir: "out".into(), filter: None, scale: 1, still: false, jobs: None, list: false, at: None };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--4k" => a.scale = 2,
            "--png-still" => a.still = true,
            "--list" => a.list = true,
            "--at" => {
                a.at = Some(it.next().context("--at needs a time in seconds")?.parse()?);
                a.still = true;
            }
            "--jobs" | "-j" => a.jobs = Some(it.next().context("--jobs needs a number")?.parse()?),
            "-h" | "--help" => {
                println!("usage: motion <out_dir> [prefixes,comma,separated | all] [--4k] [--png-still] [--at SECONDS] [--jobs N] [--list]");
                std::process::exit(0);
            }
            s if s.starts_with("--") => bail!("unknown flag {s}"),
            _ => pos.push(arg),
        }
    }
    if let Some(d) = pos.first() {
        a.out_dir = d.into();
    }
    if let Some(f) = pos.get(1).filter(|f| f.as_str() != "all") {
        a.filter = Some(f.split(',').map(str::to_string).collect());
    }
    Ok(a)
}

fn main() -> Result<()> {
    let args = parse_args()?;
    if let Some(j) = args.jobs {
        rayon::ThreadPoolBuilder::new().num_threads(j).build_global()?;
    }
    fonts::init()?;
    text::set_scale(args.scale as f32);
    let all = scenes::all();
    if args.list {
        for s in &all {
            println!("{:<34} {:>5.1} s", s.name, s.dur);
        }
        return Ok(());
    }
    let selected: Vec<&Scene> = all
        .iter()
        .filter(|s| args.filter.as_ref().is_none_or(|f| f.iter().any(|p| s.name.starts_with(p.as_str()))))
        .collect();
    if selected.is_empty() {
        bail!("no scene matches {:?} (try --list)", args.filter);
    }
    std::fs::create_dir_all(&args.out_dir)?;
    let s = args.scale as f32;
    let bg = Background::new(s);
    let t_all = Instant::now();
    if args.still {
        selected.par_iter().try_for_each(|sc| -> Result<()> {
            let built = Built::new(&sc.els, s);
            let mut frame = bg.new_frame();
            let t = args.at.unwrap_or(sc.dur - 0.05).max(0.0);
            draw(&bg, &built, &mut frame, t);
            save_png(&frame, &args.out_dir.join(format!("{}.png", sc.name)))?;
            println!("still {}", sc.name);
            Ok(())
        })?;
        println!("done in {:.1} s", t_all.elapsed().as_secs_f32());
        return Ok(());
    }
    for sc in selected {
        let fin = args.out_dir.join(format!("{}.mp4", sc.name));
        if fin.exists() {
            println!("skip (exists) {}", sc.name);
            continue;
        }
        let t0 = Instant::now();
        let built = Built::new(&sc.els, s);
        let frames = (sc.dur * FPS as f32).round() as u32;
        render_video(&bg, &built, frames, args.scale, &args.out_dir, &sc.name)?;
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

fn render_video(bg: &Background, built: &Built, frames: u32, scale: u32, dir: &Path, name: &str) -> Result<()> {
    let (w, h) = (1920 * scale, 1080 * scale);
    let tmp = dir.join(format!("{name}.part.mp4"));
    let crf = if scale == 2 { "17" } else { "18" };
    let mut ff = Command::new("ffmpeg")
        .args(["-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "yuv420p", "-s", &format!("{w}x{h}"), "-framerate", &FPS.to_string(), "-i", "-"])
        .args(["-c:v", "libx264", "-preset", "veryfast", "-crf", crf, "-pix_fmt", "yuv420p", "-r", &FPS.to_string(), "-movflags", "+faststart"])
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
                draw(bg, built, fr, (start + j as u32) as f32 / FPS as f32);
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
