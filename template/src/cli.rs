// SPDX-License-Identifier: MIT
//! Options shared by every command that writes pictures (render, still, watch, intro, frame), so
//! they mean the same everywhere: size, format, transparency, encoder and frame rate.
use crate::output::{self, Codec, Encoder, Format};
use anyhow::{Result, bail};
use clap::Args;

/// Output size.
#[derive(Args, Clone, Debug)]
pub struct Size {
    /// Resolution multiplier: 1 = the canvas size (1920x1080), 2 = double (3840x2160).
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u32).range(1..=4), conflicts_with_all = ["four_k", "hd"])]
    pub scale: Option<u32>,
    /// 3840x2160 (same as `--scale 2`).
    #[arg(long = "4k", conflicts_with = "hd")]
    pub four_k: bool,
    /// 1920x1080 (same as `--scale 1`).
    #[arg(long = "1080")]
    pub hd: bool,
}

impl Size {
    /// The scale, or `default` when no size option was given.
    pub fn get(&self, default: u32) -> u32 {
        if self.four_k {
            2
        } else if self.hd {
            1
        } else {
            self.scale.unwrap_or(default)
        }
    }
}

/// Format, transparency, encoder and frame rate of a video output.
#[derive(Args, Clone, Debug)]
pub struct Encode {
    /// Output format [default: mp4, or mov with --transparent].
    #[arg(long, value_enum)]
    pub format: Option<Format>,
    /// Leave out the background and keep alpha, for overlays in your editor (mov, webm or png).
    #[arg(long)]
    pub transparent: bool,
    /// H.264 encoder for MP4: auto = ffmpeg if installed, else built-in x264, else built-in OpenH264.
    #[arg(long, value_enum, default_value = "auto")]
    pub encoder: Encoder,
    /// Frames per second [default: the scene file's fps; 30 for intro and frame].
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u32).range(1..=240))]
    pub fps: Option<u32>,
    /// H.264 quality, lower = better: x264/ffmpeg CRF (OpenH264: quantizer CRF+2) [default: 17 at 4K, 18 below].
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u8).range(0..=51))]
    pub crf: Option<u8>,
    /// Overwrite outputs that already exist.
    #[arg(long, short = 'f')]
    pub force: bool,
}

/// The format and encoder for an output, after resolving the defaults (printed when a built-in
/// encoder is used, so it's always clear what wrote the file).
pub fn resolve(e: &Encode) -> Result<(Format, Codec)> {
    let format = e.format.unwrap_or(if e.transparent { Format::Mov } else { Format::Mp4 });
    if e.transparent && !format.alpha() {
        bail!("{format:?} can't store transparency; use --format mov, webm or png");
    }
    let has_ffmpeg = format != Format::Png && output::ffmpeg_available();
    let codec = pick_codec(format, e.encoder, has_ffmpeg)?;
    match codec {
        Codec::X264 => println!("encoding with the built-in x264"),
        Codec::Openh264 => println!("encoding with the built-in OpenH264"),
        Codec::Ffmpeg => {}
    }
    Ok((format, codec))
}

/// Resolve `--encoder` for `format`: auto = ffmpeg if installed, else built-in x264, else OpenH264.
pub fn pick_codec(format: Format, enc: Encoder, has_ffmpeg: bool) -> Result<Codec> {
    use Encoder as E;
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
