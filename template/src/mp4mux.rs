// SPDX-License-Identifier: MIT
//! A small MP4 (ISO BMFF) / QuickTime writer for one H.264 video track and an optional 24-bit PCM
//! sound track, used with the built-in encoders. Samples are spooled to a temporary file while
//! encoding; `finish` writes ftyp + moov + mdat (moov first = "faststart", so playback can begin
//! before the whole file is downloaded). Sound is stored as QuickTime `lpcm` (SoundDescription
//! version 2, little-endian signed 24-bit), so files with sound are written as `.mov`.
#![cfg_attr(not(x264), allow(dead_code))]
use crate::audio::Audio;
use anyhow::{Context, Result, bail};
use std::fs::File;
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

struct Sample {
    size: u32,
    pts: i64,
    dts: i64,
    key: bool,
}

pub struct Mp4Writer {
    w: u32,
    h: u32,
    fps: u32,
    sps: Vec<u8>,
    pps: Vec<u8>,
    spool_path: PathBuf,
    spool: BufWriter<File>,
    samples: Vec<Sample>,
    /// QuickTime file (`.mov`) instead of MP4
    qt: bool,
}

/// Media timescale ticks per frame (timescale = fps * TICKS).
const TICKS: u32 = 512;

impl Mp4Writer {
    pub fn new(w: u32, h: u32, fps: u32, sps: Vec<u8>, pps: Vec<u8>, spool_path: PathBuf, qt: bool) -> Result<Mp4Writer> {
        if sps.len() < 4 {
            bail!("bad SPS");
        }
        let spool = BufWriter::new(File::create(&spool_path).with_context(|| format!("creating {}", spool_path.display()))?);
        Ok(Mp4Writer { w, h, fps, sps, pps, spool_path, spool, samples: vec![], qt })
    }

    pub fn add(&mut self, data: &[u8], pts: i64, dts: i64, key: bool) -> Result<()> {
        self.spool.write_all(data)?;
        self.samples.push(Sample { size: data.len() as u32, pts, dts, key });
        Ok(())
    }

    /// Write the file. `audio` (QuickTime files only) is stored after the video as one chunk.
    pub fn finish(mut self, out: &Path, audio: Option<&Audio>) -> Result<()> {
        self.spool.flush()?;
        let n = self.samples.len();
        if n == 0 {
            bail!("no frames were encoded");
        }
        // decode times start at 0; composition offset = pts - dts (in frames)
        let dts0 = self.samples[0].dts;
        let ctts: Vec<i64> = self.samples.iter().map(|s| s.pts - s.dts).collect();
        let first_pts = self.samples.iter().map(|s| s.pts).min().unwrap();
        // the edit list skips the B-frame delay so the first frame shows at t = 0
        let media_start = (first_pts - dts0).max(0) as u64 * TICKS as u64;
        let timescale = self.fps * TICKS;
        let duration = n as u64 * TICKS as u64;
        let movie_timescale = 1000u32;
        let movie_duration = (n as u64 * 1000).div_ceil(self.fps as u64);
        let video_size: u64 = self.samples.iter().map(|s| s.size as u64).sum();
        let pcm = audio.map(|a| a.s24le());
        let mdat_size = video_size + pcm.as_ref().map_or(0, |p| p.len() as u64);
        let qt = self.qt || audio.is_some();
        // QuickTime handler boxes name their component type; ISO files leave it 0
        let hdlr_type = if qt { b"mhlr".to_vec() } else { be32(0) };

        let build_moov = |chunk_offset: u64| -> Vec<u8> {
            let mut stbl = vec![];
            stbl.extend(boxed(b"stsd", &full(0, 0, &[be32(1), avc1(self.w, self.h, &self.sps, &self.pps)].concat())));
            stbl.extend(boxed(b"stts", &full(0, 0, &[be32(1), be32(n as u32), be32(TICKS)].concat())));
            if ctts.iter().any(|&c| c != 0) {
                let mut runs: Vec<(u32, i64)> = vec![];
                for &c in &ctts {
                    match runs.last_mut() {
                        Some((cnt, v)) if *v == c => *cnt += 1,
                        _ => runs.push((1, c)),
                    }
                }
                let mut body = be32(runs.len() as u32);
                for (cnt, v) in runs {
                    body.extend(be32(cnt));
                    body.extend(be32((v * TICKS as i64) as u32));
                }
                stbl.extend(boxed(b"ctts", &full(0, 0, &body)));
            }
            let keys: Vec<u32> = self.samples.iter().enumerate().filter(|(_, s)| s.key).map(|(i, _)| i as u32 + 1).collect();
            let mut stss = be32(keys.len() as u32);
            keys.iter().for_each(|k| stss.extend(be32(*k)));
            stbl.extend(boxed(b"stss", &full(0, 0, &stss)));
            let mut stsz = [be32(0), be32(n as u32)].concat();
            self.samples.iter().for_each(|s| stsz.extend(be32(s.size)));
            stbl.extend(boxed(b"stsz", &full(0, 0, &stsz)));
            stbl.extend(boxed(b"stsc", &full(0, 0, &[be32(1), be32(1), be32(n as u32), be32(1)].concat())));
            stbl.extend(boxed(b"co64", &full(0, 0, &[be32(1), be64(chunk_offset)].concat())));

            let dref = boxed(b"dref", &full(0, 0, &[be32(1), boxed(b"url ", &full(0, 1, &[]))].concat()));
            let minf = boxed(b"minf", &[boxed(b"vmhd", &full(0, 1, &[0u8; 8])), boxed(b"dinf", &dref), boxed(b"stbl", &stbl)].concat());
            let mdhd = full(0, 0, &[be32(0), be32(0), be32(timescale), be32(duration as u32), vec![0x55, 0xC4, 0, 0]].concat()); // language "und"
            let hdlr = full(0, 0, &[hdlr_type.clone(), b"vide".to_vec(), vec![0; 12], b"VideoHandler\0".to_vec()].concat());
            let mdia = boxed(b"mdia", &[boxed(b"mdhd", &mdhd), boxed(b"hdlr", &hdlr), minf].concat());
            let elst = full(0, 0, &[be32(1), be32(movie_duration as u32), be32(media_start as u32), be32(0x0001_0000)].concat());
            let edts = boxed(b"edts", &boxed(b"elst", &elst));
            let tkhd = full(
                0,
                3,
                &[be32(0), be32(0), be32(1), be32(0), be32(movie_duration as u32), vec![0; 8], vec![0; 4], vec![0; 4], matrix(), be32(self.w << 16), be32(self.h << 16)].concat(),
            );
            let trak = boxed(b"trak", &[boxed(b"tkhd", &tkhd), edts, mdia].concat());
            let sound = audio.map(|a| sound_trak(a, chunk_offset + video_size, &hdlr_type));
            let movie_duration = match audio {
                Some(a) => movie_duration.max((a.frames() as u64 * 1000).div_ceil(a.rate as u64)),
                None => movie_duration,
            };
            let next_track = if sound.is_some() { 3 } else { 2 };
            let mvhd = full(
                0,
                0,
                &[be32(0), be32(0), be32(movie_timescale), be32(movie_duration as u32), be32(0x0001_0000), vec![0x01, 0x00], vec![0; 10], matrix(), vec![0; 24], be32(next_track)].concat(),
            );
            boxed(b"moov", &[boxed(b"mvhd", &mvhd), trak, sound.unwrap_or_default()].concat())
        };

        let ftyp = if qt {
            boxed(b"ftyp", &[b"qt  ".to_vec(), be32(0x200), b"qt  ".to_vec()].concat())
        } else {
            boxed(b"ftyp", &[b"isom".to_vec(), be32(512), b"isomiso2avc1mp41".to_vec()].concat())
        };
        let moov_len = build_moov(0).len() as u64;
        let mdat_header = 16u64; // 64-bit size form
        let chunk_offset = ftyp.len() as u64 + moov_len + mdat_header;
        let moov = build_moov(chunk_offset);

        let mut f = BufWriter::new(File::create(out).with_context(|| format!("creating {}", out.display()))?);
        f.write_all(&ftyp)?;
        f.write_all(&moov)?;
        f.write_all(&be32(1))?;
        f.write_all(b"mdat")?;
        f.write_all(&be64(mdat_size + mdat_header))?;
        let mut spool = self.spool.into_inner().map_err(|e| e.into_error())?;
        spool.seek(SeekFrom::Start(0))?;
        drop(spool);
        let mut rd = File::open(&self.spool_path)?;
        let mut buf = vec![0u8; 1 << 20];
        loop {
            let k = rd.read(&mut buf)?;
            if k == 0 {
                break;
            }
            f.write_all(&buf[..k])?;
        }
        if let Some(p) = &pcm {
            f.write_all(p)?;
        }
        f.flush()?;
        drop(rd);
        let _ = std::fs::remove_file(&self.spool_path);
        Ok(())
    }
}

/// The sound track: one chunk of interleaved little-endian 24-bit PCM at `offset`.
fn sound_trak(a: &Audio, offset: u64, hdlr_type: &[u8]) -> Vec<u8> {
    let n = a.frames() as u32;
    let bytes_per_frame = 3 * a.channels as u32;
    // SoundDescription version 2 (QuickTime File Format, "Sound Sample Description (Version 2)")
    let mut d = vec![0u8; 6];
    d.extend([0, 1]); // data reference index
    d.extend([0, 2, 0, 0]); // version 2, revision 0
    d.extend(be32(0)); // vendor
    d.extend([0, 3, 0, 16]); // always 3, always 16
    d.extend([0xFF, 0xFE, 0, 0]); // always -2, always 0
    d.extend(be32(0x0001_0000)); // always 65536
    d.extend(be32(72)); // size of this structure
    d.extend((a.rate as f64).to_bits().to_be_bytes());
    d.extend(be32(a.channels as u32));
    d.extend(be32(0x7F00_0000));
    d.extend(be32(24)); // bits per channel
    d.extend(be32(4 | 8)); // kAudioFormatFlagIsSignedInteger | IsPacked (little-endian)
    d.extend(be32(bytes_per_frame)); // bytes per packet
    d.extend(be32(1)); // frames per packet
    let lpcm = boxed(b"lpcm", &d);
    let mut stbl = vec![];
    stbl.extend(boxed(b"stsd", &full(0, 0, &[be32(1), lpcm].concat())));
    stbl.extend(boxed(b"stts", &full(0, 0, &[be32(1), be32(n), be32(1)].concat())));
    stbl.extend(boxed(b"stsz", &full(0, 0, &[be32(bytes_per_frame), be32(n)].concat())));
    stbl.extend(boxed(b"stsc", &full(0, 0, &[be32(1), be32(1), be32(n), be32(1)].concat())));
    stbl.extend(boxed(b"co64", &full(0, 0, &[be32(1), be64(offset)].concat())));
    let dref = boxed(b"dref", &full(0, 0, &[be32(1), boxed(b"url ", &full(0, 1, &[]))].concat()));
    let minf = boxed(b"minf", &[boxed(b"smhd", &full(0, 0, &[0u8; 4])), boxed(b"dinf", &dref), boxed(b"stbl", &stbl)].concat());
    let mdhd = full(0, 0, &[be32(0), be32(0), be32(a.rate), be32(n), vec![0x55, 0xC4, 0, 0]].concat());
    let hdlr = full(0, 0, &[hdlr_type.to_vec(), b"soun".to_vec(), vec![0; 12], b"SoundHandler\0".to_vec()].concat());
    let mdia = boxed(b"mdia", &[boxed(b"mdhd", &mdhd), boxed(b"hdlr", &hdlr), minf].concat());
    let ms = (n as u64 * 1000).div_ceil(a.rate as u64) as u32;
    let elst = full(0, 0, &[be32(1), be32(ms), be32(0), be32(0x0001_0000)].concat());
    let edts = boxed(b"edts", &boxed(b"elst", &elst));
    // track 2, enabled + in movie, alternate group 1, volume 1.0
    let tkhd = full(0, 3, &[be32(0), be32(0), be32(2), be32(0), be32(ms), vec![0; 8], vec![0, 0, 0, 1], vec![0x01, 0x00, 0, 0], matrix(), be32(0), be32(0)].concat());
    boxed(b"trak", &[boxed(b"tkhd", &tkhd), edts, mdia].concat())
}

/// Copy the H.264 video of `src` (an MP4 made by the built-in encoders: constant frame rate,
/// timescale = fps x 512) into a QuickTime file `out` with `audio` as its sound track.
pub fn remux_with_audio(src: &Path, audio: &Audio, out: &Path) -> Result<()> {
    let tr = crate::mp4read::video_track(src)?;
    if !tr.is_h264() || tr.sps.is_empty() || tr.pps.is_empty() || tr.timescale % TICKS != 0 {
        bail!("{} was not written by motion's built-in encoder", src.display());
    }
    let fps = tr.timescale / TICKS;
    let spool = out.with_extension("part.h264");
    let mut w = Mp4Writer::new(tr.width, tr.height, fps, tr.sps[0].clone(), tr.pps[0].clone(), spool, true)?;
    let mut rd = crate::mp4read::Reader::open(src)?;
    let tick = TICKS as i64;
    for s in &tr.samples {
        w.add(&rd.read(s)?, s.cts / tick, s.dts / tick, s.key)?;
    }
    let tmp = out.with_extension("part.mov");
    w.finish(&tmp, Some(audio))?;
    std::fs::rename(&tmp, out)?;
    Ok(())
}

fn be32(v: u32) -> Vec<u8> {
    v.to_be_bytes().to_vec()
}

fn be64(v: u64) -> Vec<u8> {
    v.to_be_bytes().to_vec()
}

fn boxed(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    [be32(8 + body.len() as u32), kind.to_vec(), body.to_vec()].concat()
}

/// Full box: version + 24-bit flags + body.
fn full(version: u8, flags: u32, body: &[u8]) -> Vec<u8> {
    let mut v = vec![version, (flags >> 16) as u8, (flags >> 8) as u8, flags as u8];
    v.extend_from_slice(body);
    v
}

fn matrix() -> Vec<u8> {
    [0x0001_0000u32, 0, 0, 0, 0x0001_0000, 0, 0, 0, 0x4000_0000].iter().flat_map(|v| v.to_be_bytes()).collect()
}

fn avc1(w: u32, h: u32, sps: &[u8], pps: &[u8]) -> Vec<u8> {
    let mut avcc = vec![1, sps[1], sps[2], sps[3], 0xFF, 0xE1];
    avcc.extend((sps.len() as u16).to_be_bytes());
    avcc.extend_from_slice(sps);
    avcc.push(1);
    avcc.extend((pps.len() as u16).to_be_bytes());
    avcc.extend_from_slice(pps);
    if matches!(sps[1], 100 | 110 | 122 | 144) {
        // High profile extension: 4:2:0, 8-bit, no SPS extensions
        avcc.extend([0xFC | 1, 0xF8, 0xF8, 0]);
    }
    // colour: BT.601 matrix (bt470bg = 5), limited range; primaries/transfer unspecified (2)
    let colr = boxed(b"colr", &[b"nclx".to_vec(), vec![0, 2, 0, 2, 0, 5, 0]].concat());
    let mut body = vec![0u8; 6];
    body.extend([0, 1]); // data reference index
    body.extend([0u8; 16]);
    body.extend((w as u16).to_be_bytes());
    body.extend((h as u16).to_be_bytes());
    body.extend(be32(0x0048_0000)); // 72 dpi
    body.extend(be32(0x0048_0000));
    body.extend(be32(0));
    body.extend([0, 1]); // frame count
    body.extend([0u8; 32]); // compressor name
    body.extend([0, 0x18]); // depth
    body.extend([0xFF, 0xFF]); // pre-defined -1
    body.extend(boxed(b"avcC", &avcc));
    body.extend(colr);
    boxed(b"avc1", &body)
}
