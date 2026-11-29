// SPDX-License-Identifier: MIT
//! The bundled OpenH264 encoder (Cisco, BSD-2-Clause; compiled from source by the `openh264`
//! crate). Constrained Baseline profile at a constant quantizer: no B-frames, so every input
//! frame comes back at once as one MP4 sample (pts = dts).
use anyhow::{Context, Result, bail};
use openh264::OpenH264API;
use openh264::encoder::{
    Complexity, EncoderConfig, FrameRate, FrameType, IntraFramePeriod, MatrixCoefficients, QpRange, RateControlMode, TransferCharacteristics, UsageType, VuiConfig,
};
use openh264::formats::YUVSlices;

/// One encoded frame: length-prefixed NAL units (an MP4 sample), plus the SPS/PPS when the
/// encoder emitted them (with every IDR frame).
pub struct Packet {
    pub data: Vec<u8>,
    pub key: bool,
    pub sps: Option<Vec<u8>>,
    pub pps: Option<Vec<u8>>,
}

pub struct Encoder {
    enc: openh264::encoder::Encoder,
    w: usize,
    h: usize,
}

// used from one thread at a time (the writer thread)
unsafe impl Send for Encoder {}

impl Encoder {
    /// I420 input of `w` x `h` (even), constant `fps`, quantizer `qp` (0 = best .. 51).
    pub fn open(w: u32, h: u32, fps: u32, qp: u8) -> Result<Encoder> {
        // BT.601 matrix, limited range, primaries/transfer unspecified: the same tags as the x264
        // and ffmpeg paths.
        let vui = VuiConfig::new()
            .color_primaries(openh264::encoder::ColorPrimaries::Unspecified)
            .transfer_characteristics(TransferCharacteristics::Unspecified)
            .matrix_coefficients(MatrixCoefficients::Bt470Bg)
            .full_range(false);
        // Constant quantizer: OpenH264 ignores the QP range with rate control off, but honours it
        // (min = max) in buffer-based mode; the bitrate is then only a ceiling it never reaches.
        // (Only the real-time usage types are accepted by this OpenH264 version.)
        let cfg = EncoderConfig::new()
            .usage_type(UsageType::CameraVideoRealTime)
            .rate_control_mode(RateControlMode::Bufferbased)
            .qp(QpRange::new(qp, qp))
            .bitrate(openh264::encoder::BitRate::from_bps(80_000_000))
            .skip_frames(false)
            .max_frame_rate(FrameRate::from_hz(fps as f32))
            .complexity(Complexity::High)
            .background_detection(false)
            .intra_frame_period(IntraFramePeriod::from_num_frames(250))
            .vui(vui);
        let enc = openh264::encoder::Encoder::with_api_config(OpenH264API::from_source(), cfg).context("could not open the built-in OpenH264 encoder")?;
        Ok(Encoder { enc, w: w as usize, h: h as usize })
    }

    pub fn encode(&mut self, yuv: &[u8]) -> Result<Packet> {
        let (w, h) = (self.w, self.h);
        let (ys, cs) = (w * h, (w / 2) * (h / 2));
        assert_eq!(yuv.len(), ys + 2 * cs);
        let src = YUVSlices::new((&yuv[..ys], &yuv[ys..ys + cs], &yuv[ys + cs..]), (w, h), (w, w / 2, w / 2));
        let bs = self.enc.encode(&src).context("OpenH264 encode error")?;
        let key = matches!(bs.frame_type(), FrameType::IDR | FrameType::I);
        let mut pkt = Packet { data: vec![], key, sps: None, pps: None };
        for l in 0..bs.num_layers() {
            let layer = bs.layer(l).unwrap();
            for n in 0..layer.nal_count() {
                let nal = strip_start_code(layer.nal_unit(n).unwrap());
                match nal.first().map(|b| b & 0x1f) {
                    None => {}
                    Some(7) => pkt.sps = Some(nal.to_vec()),
                    Some(8) => pkt.pps = Some(nal.to_vec()),
                    Some(_) => {
                        pkt.data.extend((nal.len() as u32).to_be_bytes());
                        pkt.data.extend_from_slice(nal);
                    }
                }
            }
        }
        if pkt.data.is_empty() {
            bail!("OpenH264 returned no picture for a frame");
        }
        Ok(pkt)
    }
}

/// Drop the Annex B start code (00 00 01 or 00 00 00 01) in front of a NAL unit.
fn strip_start_code(nal: &[u8]) -> &[u8] {
    if nal.starts_with(&[0, 0, 0, 1]) {
        &nal[4..]
    } else if nal.starts_with(&[0, 0, 1]) {
        &nal[3..]
    } else {
        nal
    }
}
