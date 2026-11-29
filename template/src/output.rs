//! Writing rendered frames: MP4 (H.264), MOV (ProRes 4444 with alpha), WebM (VP9 with alpha),
//! PNG sequences and single PNGs.
//!
//! Frames are rendered in parallel batches; each frame is converted to what its sink needs (YUV
//! 4:2:0, straight RGBA, or a PNG file) on the render threads, and a writer thread streams the
//! finished batch to the encoder while the next batch renders.
use crate::background::Background;
use crate::scene::Built;
use anyhow::{Context, Result, bail};
use rayon::prelude::*;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use tiny_skia::Pixmap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum Format {
    /// H.264 MP4 (no transparency)
    Mp4,
    /// ProRes 4444 MOV with alpha (for editors)
    Mov,
    /// VP9 WebM with alpha
    Webm,
    /// numbered PNG frames in a folder per scene
    Png,
}

impl Format {
    pub fn ext(self) -> &'static str {
        match self {
            Format::Mp4 => "mp4",
            Format::Mov => "mov",
            Format::Webm => "webm",
            Format::Png => "",
        }
    }
    pub fn alpha(self) -> bool {
        self != Format::Mp4
    }
}

/// Where the finished file / folder for a scene goes.
pub fn target(dir: &Path, name: &str, f: Format) -> PathBuf {
    match f {
        Format::Png => dir.join(name),
        _ => dir.join(format!("{name}.{}", f.ext())),
    }
}

/// Premultiplied RGBA -> straight RGBA (in place). Opaque pixels are unchanged.
pub fn unpremultiply(px: &mut [u8]) {
    for p in px.as_chunks_mut::<4>().0 {
        let a = p[3] as u32;
        if a == 255 || a == 0 {
            continue;
        }
        for c in &mut p[..3] {
            *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
        }
    }
}

/// PNG with fast compression (the default level is ~10x slower for little gain). Handles alpha.
pub fn save_png(frame: &Pixmap, path: &Path) -> Result<()> {
    let f = std::io::BufWriter::new(std::fs::File::create(path).with_context(|| format!("creating {}", path.display()))?);
    let mut enc = png::Encoder::new(f, frame.width(), frame.height());
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::Fast);
    if frame.data().as_chunks::<4>().0.iter().all(|p| p[3] == 255) {
        enc.write_header()?.write_image_data(frame.data())?;
    } else {
        let mut straight = frame.data().to_vec();
        unpremultiply(&mut straight);
        enc.write_header()?.write_image_data(&straight)?;
    }
    Ok(())
}

/// RGBA (opaque) -> planar YUV 4:2:0, BT.601 limited range: the same conversion ffmpeg applied
/// in the old Chrome pipeline, so colors match earlier videos.
pub fn rgba_to_yuv420(fr: &Pixmap, out: &mut [u8]) {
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

pub fn ffmpeg_available() -> bool {
    Command::new("ffmpeg").arg("-version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

/// What one scene's frames are written to.
enum Sink {
    Ffmpeg { child: Child, stdin: ChildStdin },
    Png { dir: PathBuf },
}

/// Per-frame payload format the render threads produce.
#[derive(Clone, Copy, PartialEq)]
enum Payload {
    Yuv420,
    Rgba,
    None,
}

fn spawn_ffmpeg(format: Format, (w, h): (u32, u32), fps: u32, crf: &str, out: &Path) -> Result<(Child, ChildStdin)> {
    let pix_in = if format == Format::Mp4 { "yuv420p" } else { "rgba" };
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", pix_in, "-s", &format!("{w}x{h}"), "-framerate", &fps.to_string(), "-i", "-"]);
    match format {
        Format::Mp4 => cmd.args(["-c:v", "libx264", "-preset", "veryfast", "-crf", crf, "-pix_fmt", "yuv420p", "-movflags", "+faststart"]),
        Format::Mov => cmd.args(["-c:v", "prores_ks", "-profile:v", "4444", "-pix_fmt", "yuva444p10le", "-alpha_bits", "16", "-vendor", "apl0"]),
        Format::Webm => cmd.args(["-c:v", "libvpx-vp9", "-pix_fmt", "yuva420p", "-crf", "18", "-b:v", "0", "-row-mt", "1", "-deadline", "good", "-cpu-used", "4", "-auto-alt-ref", "0"]),
        Format::Png => unreachable!(),
    };
    // Tag as BT.601 limited range: what the pixels are (and what the old Chrome renders were tagged
    // with). Untagged HD video is shown as BT.709, which shifts the colors.
    cmd.args(["-r", &fps.to_string(), "-colorspace", "bt470bg", "-color_range", "tv"]).arg(out);
    let mut child = cmd.stdin(Stdio::piped()).spawn().context("starting ffmpeg (is it installed and on PATH?)")?;
    let stdin = child.stdin.take().unwrap();
    Ok((child, stdin))
}

/// Render one scene to `dir` in `format`. Writes to a `.part` name and renames when done.
#[allow(clippy::too_many_arguments)]
pub fn render_scene(bg: &Background, built: &Built, frames: u32, fps: u32, (w, h): (u32, u32), scale: u32, format: Format, dir: &Path, name: &str) -> Result<()> {
    let fin = target(dir, name, format);
    let tmp = match format {
        Format::Png => dir.join(format!("{name}.part")),
        _ => dir.join(format!("{name}.part.{}", format.ext())),
    };
    let crf = if scale >= 2 { "17" } else { "18" };
    let (mut sink, payload) = match format {
        Format::Png => {
            if tmp.exists() {
                std::fs::remove_dir_all(&tmp)?;
            }
            std::fs::create_dir_all(&tmp)?;
            (Sink::Png { dir: tmp.clone() }, Payload::None)
        }
        Format::Mp4 => {
            let (child, stdin) = spawn_ffmpeg(format, (w, h), fps, crf, &tmp)?;
            (Sink::Ffmpeg { child, stdin }, Payload::Yuv420)
        }
        Format::Mov | Format::Webm => {
            let (child, stdin) = spawn_ffmpeg(format, (w, h), fps, crf, &tmp)?;
            (Sink::Ffmpeg { child, stdin }, Payload::Rgba)
        }
    };
    let payload_len = match payload {
        Payload::Yuv420 => (w * h + 2 * (w / 2) * (h / 2)) as usize,
        Payload::Rgba => (w * h * 4) as usize,
        Payload::None => 0,
    };
    let png_dir = match &sink {
        Sink::Png { dir } => Some(dir.clone()),
        _ => None,
    };
    let digits = frames.max(1).to_string().len().max(5);

    let batch = (rayon::current_num_threads() * 2).max(2);
    type Buf = (Pixmap, Vec<u8>);
    let (to_writer, writer_rx) = mpsc::sync_channel::<(Vec<Buf>, usize)>(1);
    let (to_render, free_rx) = mpsc::channel::<Vec<Buf>>();
    let mut stdin = match &mut sink {
        Sink::Ffmpeg { stdin, .. } => Some(stdin),
        Sink::Png { .. } => None,
    };
    let render_result = std::thread::scope(|sc| -> Result<()> {
        let writer = sc.spawn(move || -> std::io::Result<()> {
            for (bufs, n) in writer_rx {
                if let Some(stdin) = stdin.as_deref_mut() {
                    for (_, data) in &bufs[..n] {
                        stdin.write_all(data)?;
                    }
                }
                let _ = to_render.send(bufs);
            }
            Ok(())
        });
        let mut pool: Vec<Vec<Buf>> = (0..2).map(|_| (0..batch).map(|_| (bg.new_frame(), vec![0u8; payload_len])).collect()).collect();
        let mut start = 0;
        let mut err: Option<anyhow::Error> = None;
        while start < frames {
            let mut bufs = match pool.pop() {
                Some(b) => b,
                None => match free_rx.recv() {
                    Ok(b) => b,
                    Err(_) => break, // writer died; its error is reported below
                },
            };
            let n = (frames - start).min(batch as u32) as usize;
            let r: Result<()> = bufs[..n].par_iter_mut().enumerate().try_for_each(|(j, (fr, data))| {
                let i = start + j as u32;
                bg.draw(fr, i as f32 / fps as f32);
                built.render(fr, i as f32 / fps as f32);
                match payload {
                    Payload::Yuv420 => rgba_to_yuv420(fr, data),
                    Payload::Rgba => {
                        data.copy_from_slice(fr.data());
                        unpremultiply(data);
                    }
                    Payload::None => save_png(fr, &png_dir.as_ref().unwrap().join(format!("{i:0digits$}.png")))?,
                }
                Ok(())
            });
            if let Err(e) = r {
                err = Some(e);
                break;
            }
            if to_writer.send((bufs, n)).is_err() {
                break;
            }
            start += n as u32;
        }
        drop(to_writer);
        let w = writer.join().unwrap().context("writing frames to ffmpeg");
        if let Some(e) = err {
            return Err(e);
        }
        w
    });
    if let Sink::Ffmpeg { mut child, stdin } = sink {
        drop(stdin);
        let status = child.wait()?;
        render_result?;
        if !status.success() {
            bail!("ffmpeg failed for {name}");
        }
    } else {
        render_result?;
    }
    if fin.exists() && format == Format::Png {
        std::fs::remove_dir_all(&fin)?;
    }
    std::fs::rename(&tmp, &fin)?;
    Ok(())
}
