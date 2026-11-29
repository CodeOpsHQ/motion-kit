// SPDX-License-Identifier: MIT
//! A small MP4 (ISO BMFF) writer for one H.264 video track, used with the built-in encoder.
//! Samples are spooled to a temporary file while encoding; `finish` writes ftyp + moov + mdat
//! (moov first = "faststart", so playback can begin before the whole file is downloaded).
#![cfg_attr(not(x264), allow(dead_code))]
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
}

/// Media timescale ticks per frame (timescale = fps * TICKS).
const TICKS: u32 = 512;

impl Mp4Writer {
    pub fn new(w: u32, h: u32, fps: u32, sps: Vec<u8>, pps: Vec<u8>, spool_path: PathBuf) -> Result<Mp4Writer> {
        if sps.len() < 4 {
            bail!("bad SPS");
        }
        let spool = BufWriter::new(File::create(&spool_path).with_context(|| format!("creating {}", spool_path.display()))?);
        Ok(Mp4Writer { w, h, fps, sps, pps, spool_path, spool, samples: vec![] })
    }

    pub fn add(&mut self, data: &[u8], pts: i64, dts: i64, key: bool) -> Result<()> {
        self.spool.write_all(data)?;
        self.samples.push(Sample { size: data.len() as u32, pts, dts, key });
        Ok(())
    }

    pub fn finish(mut self, out: &Path) -> Result<()> {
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
        let mdat_size: u64 = self.samples.iter().map(|s| s.size as u64).sum();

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
            let hdlr = full(0, 0, &[be32(0), b"vide".to_vec(), vec![0; 12], b"VideoHandler\0".to_vec()].concat());
            let mdia = boxed(b"mdia", &[boxed(b"mdhd", &mdhd), boxed(b"hdlr", &hdlr), minf].concat());
            let elst = full(0, 0, &[be32(1), be32(movie_duration as u32), be32(media_start as u32), be32(0x0001_0000)].concat());
            let edts = boxed(b"edts", &boxed(b"elst", &elst));
            let tkhd = full(
                0,
                3,
                &[be32(0), be32(0), be32(1), be32(0), be32(movie_duration as u32), vec![0; 8], vec![0; 4], vec![0; 4], matrix(), be32(self.w << 16), be32(self.h << 16)].concat(),
            );
            let trak = boxed(b"trak", &[boxed(b"tkhd", &tkhd), edts, mdia].concat());
            let mvhd = full(
                0,
                0,
                &[be32(0), be32(0), be32(movie_timescale), be32(movie_duration as u32), be32(0x0001_0000), vec![0x01, 0x00], vec![0; 10], matrix(), vec![0; 24], be32(2)].concat(),
            );
            boxed(b"moov", &[boxed(b"mvhd", &mvhd), trak].concat())
        };

        let ftyp = boxed(b"ftyp", &[b"isom".to_vec(), be32(512), b"isomiso2avc1mp41".to_vec()].concat());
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
        f.flush()?;
        drop(rd);
        let _ = std::fs::remove_file(&self.spool_path);
        Ok(())
    }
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
