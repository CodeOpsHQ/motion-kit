// SPDX-License-Identifier: MIT
//! `motion frame`: a screen recording inside the CodeOps HQ rounded frame, on the animated stage
//! background (the `BG_recording_frame` scene of scenes/kit.yaml), like frame-recording.sh.
//!
//! The recording is read with ffmpeg when it is installed (any format; scaled with Lanczos), or
//! else with the built-in reader (H.264 in MP4/MOV, decoded by OpenH264, scaled with Lanczos-3).
//! Either way it is converted to a constant frame rate (variable-rate screen recordings are fine).
use crate::background::{BgOpts, Background};
use crate::cli::{Encode, Size};
use crate::helpers::{div, label, o};
use crate::output::{self, Format};
use crate::paint::{R, rgba};
use crate::scene::Built;
use anyhow::{Context, Result, bail};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::Arc;
use tiny_skia::{FillRule, Mask, Pixmap, Transform};

pub const LONG_ABOUT: &str = "\
Put a screen recording into the CodeOps HQ frame: the animated stage background, a rounded
frame with a soft shadow, and the recording scaled into it.

The recording can have any size, frame rate or length; variable-frame-rate recordings are
converted to a constant rate. It is read with ffmpeg when ffmpeg is installed (any format), and
otherwise with the built-in H.264 reader (MP4/MOV, as written by OBS, macOS and Windows).
The sound of the recording is not copied (add your voiceover in the editor).";

pub const HELP: &str = "\
DECODERS (--decoder):
  auto      ffmpeg if installed, else the built-in reader (default)
  ffmpeg    any format ffmpeg reads (HEVC, VP9, AV1, MKV, ...)
  builtin   H.264 in .mp4/.mov, decoded by the bundled OpenH264

RECORDING AREA:
  4K: 3120x1755 at (360, 260); 1080p: 1560x878 at (180, 130), corners rounded 24 px (CSS).

EXAMPLES:
  motion frame PR-1.mp4 PR-1-framed.mp4              whole clip, 4K
  motion frame PR-3.mp4 PR-3-framed.mp4 24.6 4.7     4.7 s starting at 24.6 s
  motion frame demo.mp4 demo-framed.mp4 0 10 --1080  1080p output
  motion frame demo.mkv demo-framed.mp4 --label \"DEMO\"
  motion frame --mask mask-4k.png                    the mask PNG (for frame-recording.sh)
  motion frame --mask mask-1080p.png --1080";

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum Decoder {
    /// ffmpeg if installed, else the built-in reader
    Auto,
    /// external ffmpeg (any format)
    Ffmpeg,
    /// built-in: H.264 in MP4/MOV, decoded by OpenH264
    Builtin,
}

#[derive(clap::Args, Debug)]
pub struct FrameArgs {
    /// The screen recording.
    #[arg(required_unless_present = "mask", add = crate::complete::any_file())]
    pub input: Option<PathBuf>,
    /// Output file.
    #[arg(required_unless_present = "mask")]
    pub output: Option<PathBuf>,
    /// Start time in the recording, in seconds.
    #[arg(default_value_t = 0.0, value_name = "START")]
    pub start: f64,
    /// Length in seconds [default: to the end of the recording].
    #[arg(value_name = "DURATION")]
    pub duration: Option<f64>,
    /// How to read the recording.
    #[arg(long, value_enum, default_value = "auto")]
    pub decoder: Decoder,
    /// A small label at the top left (like the BG_recording_frame_labeled scene).
    #[arg(long, value_name = "TEXT")]
    pub label: Option<String>,
    /// Only write the recording-area mask (white rounded rectangle, grayscale PNG) to FILE.
    #[arg(long, value_name = "FILE.png")]
    pub mask: Option<PathBuf>,
    #[command(flatten)]
    pub size: Size,
    #[command(flatten)]
    pub enc: Encode,
}

/// The recording area in CSS px (scenes/kit.yaml), and its device-pixel rectangle at scale `s`
/// (the same numbers frame-recording.sh uses: 360,260 3120x1755 at 4K; 180,130 1560x878 at 1080p).
const AREA: R = R::new(180.0, 130.0, 1560.0, 877.5);
const RADIUS: f32 = 24.0;

fn area_px(s: u32) -> (u32, u32, u32, u32) {
    let s = s as f32;
    ((AREA.x * s) as u32, (AREA.y * s) as u32, (AREA.w * s).round() as u32, (AREA.h * s).round() as u32)
}

/// Anti-aliased coverage of the rounded recording area, `w` x `h` (device px).
fn area_mask(s: u32) -> Mask {
    let (_, _, w, h) = area_px(s);
    let mut m = Mask::new(w, h).unwrap();
    let sf = s as f32;
    if let Some(p) = crate::paint::rrect(R::new(0.0, 0.0, w as f32 / sf, h as f32 / sf), [RADIUS; 4]) {
        m.fill_path(&p, FillRule::Winding, true, Transform::from_scale(sf, sf));
    }
    m
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// One input frame, already at the recording-area size (RGBA, opaque).
type Frame = Arc<Vec<u8>>;

/// Where recording frames come from.
enum Source {
    Ffmpeg { child: Child, out: ChildStdout, len: usize, last: Option<Frame> },
    Builtin(Box<BuiltinReader>),
}

impl Source {
    fn next(&mut self) -> Result<Frame> {
        match self {
            Source::Ffmpeg { out, len, last, .. } => {
                let mut buf = vec![0u8; *len];
                match out.read_exact(&mut buf) {
                    Ok(()) => {
                        let f = Arc::new(buf);
                        *last = Some(f.clone());
                        Ok(f)
                    }
                    // the recording ended a little early: hold its last frame
                    Err(_) => last.clone().context("ffmpeg returned no frames (is the start time past the end?)"),
                }
            }
            Source::Builtin(r) => r.next(),
        }
    }
}

pub fn run(a: FrameArgs) -> Result<()> {
    let t_all = std::time::Instant::now();
    let scale = a.size.get(2);
    if let Some(p) = &a.mask {
        let m = area_mask(scale);
        let f = std::io::BufWriter::new(std::fs::File::create(p).with_context(|| format!("creating {}", p.display()))?);
        let mut enc = png::Encoder::new(f, m.width(), m.height());
        enc.set_color(png::ColorType::Grayscale);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header()?.write_image_data(m.data())?;
        println!("wrote {} ({}x{})", p.display(), m.width(), m.height());
        return Ok(());
    }
    let (input, out) = (a.input.clone().unwrap(), a.output.clone().unwrap());
    if !input.exists() {
        bail!("{} does not exist", input.display());
    }
    if out.exists() && !a.enc.force {
        bail!("{} already exists (use --force to overwrite)", out.display());
    }
    let (format, codec) = crate::cli::resolve(&a.enc)?;
    let fps = a.enc.fps.unwrap_or(30);
    let (ax, ay, aw, ah) = area_px(scale);
    let use_ffmpeg = match a.decoder {
        Decoder::Ffmpeg => {
            if !output::ffmpeg_available() {
                bail!("--decoder ffmpeg: ffmpeg was not found on PATH");
            }
            true
        }
        Decoder::Builtin => false,
        Decoder::Auto => output::ffmpeg_available(),
    };
    let (mut src, total) = if use_ffmpeg {
        let dur = match a.duration {
            Some(d) => d,
            None => (probe_duration(&input)? - a.start).max(0.1),
        };
        let mut child = Command::new("ffmpeg")
            .args(["-v", "error", "-ss", &a.start.to_string(), "-t", &dur.to_string(), "-i"])
            .arg(&input)
            .args(["-an", "-vf", &format!("fps={fps},scale={aw}:{ah}:flags=lanczos,format=rgba"), "-f", "rawvideo", "-"])
            .stdout(Stdio::piped())
            .spawn()
            .context("starting ffmpeg")?;
        let out = child.stdout.take().unwrap();
        (Source::Ffmpeg { child, out, len: (aw * ah * 4) as usize, last: None }, dur)
    } else {
        #[cfg(feature = "builtin-openh264")]
        {
            println!("reading with the built-in H.264 decoder");
            let r = BuiltinReader::open(&input, a.start, fps, aw, ah)?;
            let dur = a.duration.unwrap_or((r.duration - a.start).max(0.1));
            (Source::Builtin(Box::new(r)), dur)
        }
        #[cfg(not(feature = "builtin-openh264"))]
        bail!("this build has no built-in decoder (built without builtin-openh264); install ffmpeg")
    };
    let frames = (total * fps as f64).round().max(1.0) as u32;

    // background + frame box: the BG_recording_frame scene of scenes/kit.yaml
    crate::text::set_scale(scale as f32);
    let mut opts = BgOpts::default();
    if a.enc.transparent {
        opts.base = crate::background::Base::None;
        opts.grid = None;
        opts.glow = None;
    }
    let bg = Background::new(scale as f32, 1920.0, 1080.0, &opts);
    let th = crate::theme::theme();
    let mut els = div(AREA.x, AREA.y, AREA.w, AREA.h, o().radius(RADIUS).bg(th.bg).shadow(0, 30, 90, 0, rgba(0, 0, 0, 0.7)).shadow(0, 0, 0, 3, th.line));
    if let Some(l) = &a.label {
        els = label(&escape(l)) + els;
    }
    let built = Built::new(&els, scale as f32)?;
    let mask = area_mask(scale);

    let spec = output::Spec { frames, fps, size: ((1920 * scale), (1080 * scale)), scale, format, codec, audio: None, crf: a.enc.crf };
    let t0 = std::time::Instant::now();
    let res = output::render_video(&spec, &out, &bg.new_frame(), |_| src.next(), |fr, i, rec| {
        let t = i as f32 / fps as f32;
        bg.draw(fr, t);
        built.render(fr, t);
        composite(fr, &rec, &mask, ax, ay);
        Ok(())
    });
    if let Source::Ffmpeg { mut child, .. } = src {
        let _ = child.kill();
        let _ = child.wait();
    }
    res?;
    if format == Format::Png {
        println!("wrote {}/ ({frames} frames in {:.1} s)", out.display(), t0.elapsed().as_secs_f32());
    } else {
        println!("wrote {} ({frames} frames in {:.1} s)", out.display(), t0.elapsed().as_secs_f32());
    }
    println!("done in {:.1} s", t_all.elapsed().as_secs_f32());
    Ok(())
}

/// Composite the recording (opaque RGBA, mask-sized) at (x, y) through the rounded mask.
fn composite(fr: &mut Pixmap, rec: &[u8], mask: &Mask, x: u32, y: u32) {
    let (mw, mh) = (mask.width() as usize, mask.height() as usize);
    let fw = fr.width() as usize;
    let m = mask.data();
    let px = fr.data_mut();
    for row in 0..mh {
        for col in 0..mw {
            let a = m[row * mw + col] as u32;
            if a == 0 {
                continue;
            }
            let si = (row * mw + col) * 4;
            let di = ((y as usize + row) * fw + x as usize + col) * 4;
            if a == 255 {
                px[di..di + 3].copy_from_slice(&rec[si..si + 3]);
                px[di + 3] = 255;
            } else {
                let inv = 255 - a;
                for c in 0..3 {
                    px[di + c] = ((rec[si + c] as u32 * a + px[di + c] as u32 * inv + 127) / 255) as u8;
                }
                px[di + 3] = (a + (px[di + 3] as u32 * inv + 127) / 255).min(255) as u8;
            }
        }
    }
}

/// The length of a media file in seconds, from ffprobe.
fn probe_duration(p: &Path) -> Result<f64> {
    let o = Command::new("ffprobe").args(["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0"]).arg(p).output().context("starting ffprobe")?;
    String::from_utf8_lossy(&o.stdout).trim().parse().with_context(|| format!("could not read the length of {} (pass the duration)", p.display()))
}

// ---------------------------------------------------------------- built-in reader

/// Reads an H.264 MP4/MOV with the bundled OpenH264 decoder and delivers frames at a constant
/// rate (the frame shown at each output time), scaled to the recording area.
pub struct BuiltinReader {
    #[cfg(feature = "builtin-openh264")]
    dec: openh264::decoder::Decoder,
    rd: crate::mp4read::Reader,
    tr: crate::mp4read::VideoTrack,
    /// presentation times (seconds) in display order
    times: Vec<f64>,
    next_sample: usize,
    /// decoded frames not yet consumed, in display order: (display index, scaled RGBA)
    queue: std::collections::VecDeque<(usize, Frame)>,
    decoded: usize,
    current: Option<(usize, Frame)>,
    out_index: u64,
    start: f64,
    fps: u32,
    size: (u32, u32),
    resizer: fast_image_resize::Resizer,
    pub duration: f64,
}

#[cfg(feature = "builtin-openh264")]
impl BuiltinReader {
    fn open(path: &Path, start: f64, fps: u32, w: u32, h: u32) -> Result<BuiltinReader> {
        let tr = crate::mp4read::video_track(path).map_err(|e| anyhow::anyhow!("{e:#}; install ffmpeg to read this file"))?;
        if !tr.is_h264() {
            bail!("{} is {} video; the built-in reader only reads H.264. Install ffmpeg to read it", path.display(), String::from_utf8_lossy(&tr.codec).trim());
        }
        if tr.sps.is_empty() || tr.pps.is_empty() {
            bail!("{}: no H.264 parameter sets (avcC); install ffmpeg to read it", path.display());
        }
        let ts = tr.timescale.max(1) as f64;
        let mut times: Vec<f64> = tr.samples.iter().map(|s| s.pts as f64 / ts).collect();
        times.sort_by(f64::total_cmp);
        let duration = match (times.first(), times.last()) {
            (Some(_), Some(&l)) => l + if times.len() > 1 { (l - times[0]) / (times.len() - 1) as f64 } else { 1.0 / fps as f64 },
            _ => bail!("{} has no video frames", path.display()),
        };
        // no flush after each packet: flushing mid-stream breaks streams with B-frames
        let cfg = openh264::decoder::DecoderConfig::new().flush_after_decode(openh264::decoder::Flush::NoFlush);
        let dec = openh264::decoder::Decoder::with_api_config(openh264::OpenH264API::from_source(), cfg).context("starting the H.264 decoder")?;
        let rd = crate::mp4read::Reader::open(path)?;
        Ok(BuiltinReader {
            dec,
            rd,
            tr,
            times,
            next_sample: 0,
            queue: Default::default(),
            decoded: 0,
            current: None,
            out_index: 0,
            start,
            fps,
            size: (w, h),
            resizer: fast_image_resize::Resizer::new(),
            duration,
        })
    }

    /// Annex B bytes (start codes) of one MP4 sample; the first one gets SPS/PPS in front.
    fn annexb(&self, data: &[u8], first: bool) -> Vec<u8> {
        let mut out = Vec::with_capacity(data.len() + 64);
        if first {
            for p in self.tr.sps.iter().chain(&self.tr.pps) {
                out.extend_from_slice(&[0, 0, 0, 1]);
                out.extend_from_slice(p);
            }
        }
        let n = self.tr.nal_len;
        let mut i = 0;
        while i + n <= data.len() {
            let len = data[i..i + n].iter().fold(0usize, |a, &b| (a << 8) | b as usize);
            i += n;
            let end = (i + len).min(data.len());
            out.extend_from_slice(&[0, 0, 0, 1]);
            out.extend_from_slice(&data[i..end]);
            i = end;
        }
        out
    }

    /// Decode until one more picture is available (or the stream ends).
    fn decode_one(&mut self) -> Result<bool> {
        use openh264::formats::YUVSource;
        while self.next_sample < self.tr.samples.len() {
            let s = self.tr.samples[self.next_sample];
            let data = self.rd.read(&s)?;
            let nal = self.annexb(&data, self.next_sample == 0);
            self.next_sample += 1;
            let matrix = self.tr.matrix;
            let pic = self.dec.decode(&nal).map_err(|e| anyhow::anyhow!("H.264 decoding failed: {e} (install ffmpeg to read this file)"))?;
            let pic = pic.map(|yuv| (yuv_to_rgba(&yuv, matrix, yuv.dimensions()), yuv.dimensions()));
            if let Some((rgba, dims)) = pic {
                let f = self.scale(rgba, dims)?;
                self.queue.push_back((self.decoded, f));
                self.decoded += 1;
                return Ok(true);
            }
        }
        // drain pictures the decoder still holds
        let rest = self.dec.flush_remaining().map_err(|e| anyhow::anyhow!("H.264 decoding failed: {e}"))?;
        let mut got = false;
        let pics: Vec<(Vec<u8>, (usize, usize))> = rest.iter().map(|y| (yuv_to_rgba(y, self.tr.matrix, y.dimensions()), y.dimensions())).collect();
        for (rgba, dims) in pics {
            let f = self.scale(rgba, dims)?;
            self.queue.push_back((self.decoded, f));
            self.decoded += 1;
            got = true;
        }
        Ok(got)
    }

    fn scale(&mut self, rgba: Vec<u8>, (w, h): (usize, usize)) -> Result<Frame> {
        use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, images::Image};
        let src = Image::from_vec_u8(w as u32, h as u32, rgba, PixelType::U8x4)?;
        let mut dst = Image::new(self.size.0, self.size.1, PixelType::U8x4);
        let opts = ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::Lanczos3)).use_alpha(false);
        self.resizer.resize(&src, &mut dst, &opts)?;
        Ok(Arc::new(dst.into_vec()))
    }

    /// The frame shown at the next output time: the latest picture whose presentation time is
    /// at or before it (within half an output frame), like ffmpeg's fps filter.
    fn next(&mut self) -> Result<Frame> {
        let t = self.start + self.out_index as f64 / self.fps as f64 + 0.5 / self.fps as f64;
        self.out_index += 1;
        // index of the last picture (display order) with time <= t
        let want = self.times.partition_point(|&x| x <= t).saturating_sub(1);
        loop {
            if let Some((i, f)) = &self.current
                && *i >= want
            {
                return Ok(f.clone());
            }
            if let Some(next) = self.queue.pop_front() {
                self.current = Some(next);
                continue;
            }
            if !self.decode_one()? {
                return self.current.as_ref().map(|c| c.1.clone()).context("the recording has no frames at the start time");
            }
        }
    }
}

/// YUV 4:2:0 -> RGBA, BT.709 or BT.601 (from the file's colour tag; untagged HD = BT.709),
/// limited range.
#[cfg(feature = "builtin-openh264")]
fn yuv_to_rgba(y: &openh264::decoder::DecodedYUV, matrix: Option<u16>, (w, h): (usize, usize)) -> Vec<u8> {
    use openh264::formats::YUVSource;
    let (sy, su, sv) = y.strides();
    let (yp, up, vp) = (y.y(), y.u(), y.v());
    let bt709 = match matrix {
        Some(1) => true,
        Some(5 | 6) => false,
        _ => h >= 720,
    };
    // limited range coefficients (x 1024)
    let (rv, gu, gv, bu) = if bt709 { (1836, 218, 546, 2163) } else { (1634, 401, 832, 2066) };
    let mut out = vec![255u8; w * h * 4];
    for row in 0..h {
        for col in 0..w {
            let yy = (yp[row * sy + col] as i32 - 16) * 1192; // 255/219 x 1024
            let u = up[(row / 2) * su + col / 2] as i32 - 128;
            let v = vp[(row / 2) * sv + col / 2] as i32 - 128;
            let i = (row * w + col) * 4;
            out[i] = ((yy + rv * v + 512) >> 10).clamp(0, 255) as u8;
            out[i + 1] = ((yy - gu * u - gv * v + 512) >> 10).clamp(0, 255) as u8;
            out[i + 2] = ((yy + bu * u + 512) >> 10).clamp(0, 255) as u8;
        }
    }
    out
}

#[cfg(not(feature = "builtin-openh264"))]
impl BuiltinReader {
    fn next(&mut self) -> Result<Frame> {
        unreachable!()
    }
}
