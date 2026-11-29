// SPDX-License-Identifier: MIT
//! A small MP4 / QuickTime reader: finds the first H.264 video track and lists its samples
//! (file offset, size, decode and presentation time, keyframe). Used to add sound to files made
//! by the built-in encoders, and by the built-in decoder of `motion frame`.
//! Fragmented MP4 (moof) is not supported; ffmpeg reads those.
use anyhow::{Context, Result, bail};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub offset: u64,
    pub size: u32,
    /// decode / presentation time in track timescale units (presentation includes the edit list shift)
    pub dts: i64,
    pub pts: i64,
    /// composition time without the edit list shift (dts + ctts)
    pub cts: i64,
    pub key: bool,
}

#[derive(Debug)]
pub struct VideoTrack {
    pub width: u32,
    pub height: u32,
    /// sample entry type, e.g. `avc1`, `hvc1`
    pub codec: [u8; 4],
    pub timescale: u32,
    /// avcC: NAL length size and parameter sets (H.264 only)
    pub nal_len: usize,
    pub sps: Vec<Vec<u8>>,
    pub pps: Vec<Vec<u8>>,
    /// colour matrix from a `colr nclx` box (1 = BT.709, 5/6 = BT.601), if present
    pub matrix: Option<u16>,
    pub samples: Vec<Sample>,
}

impl VideoTrack {
    pub fn is_h264(&self) -> bool {
        matches!(&self.codec, b"avc1" | b"avc3")
    }
}

struct Bx<'a> {
    kind: [u8; 4],
    body: &'a [u8],
}

/// The child boxes of `data`.
fn boxes(mut data: &[u8]) -> Vec<Bx<'_>> {
    let mut out = vec![];
    while data.len() >= 8 {
        let mut size = u32::from_be_bytes(data[0..4].try_into().unwrap()) as u64;
        let kind: [u8; 4] = data[4..8].try_into().unwrap();
        let mut hdr = 8;
        if size == 1 && data.len() >= 16 {
            size = u64::from_be_bytes(data[8..16].try_into().unwrap());
            hdr = 16;
        } else if size == 0 {
            size = data.len() as u64;
        }
        if size < hdr as u64 || size > data.len() as u64 {
            break;
        }
        out.push(Bx { kind, body: &data[hdr..size as usize] });
        data = &data[size as usize..];
    }
    out
}

fn child<'a>(data: &'a [u8], kind: &[u8; 4]) -> Option<&'a [u8]> {
    boxes(data).into_iter().find(|b| &b.kind == kind).map(|b| b.body)
}

fn u16_at(d: &[u8], i: usize) -> u16 {
    d.get(i..i + 2).map_or(0, |b| u16::from_be_bytes(b.try_into().unwrap()))
}
fn u32_at(d: &[u8], i: usize) -> u32 {
    d.get(i..i + 4).map_or(0, |b| u32::from_be_bytes(b.try_into().unwrap()))
}
fn u64_at(d: &[u8], i: usize) -> u64 {
    d.get(i..i + 8).map_or(0, |b| u64::from_be_bytes(b.try_into().unwrap()))
}

/// Read the `moov` box of a file (anywhere in it).
fn read_moov(f: &mut File) -> Result<Vec<u8>> {
    let len = f.metadata()?.len();
    let mut pos = 0u64;
    while pos + 8 <= len {
        f.seek(SeekFrom::Start(pos))?;
        let mut h = [0u8; 16];
        f.read_exact(&mut h[..8])?;
        let mut size = u32::from_be_bytes(h[0..4].try_into().unwrap()) as u64;
        let kind: [u8; 4] = h[4..8].try_into().unwrap();
        let mut hdr = 8;
        if size == 1 {
            f.read_exact(&mut h[8..16])?;
            size = u64::from_be_bytes(h[8..16].try_into().unwrap());
            hdr = 16;
        } else if size == 0 {
            size = len - pos;
        }
        if size < hdr {
            bail!("corrupt file (bad box size)");
        }
        if &kind == b"moov" {
            let mut body = vec![0u8; (size - hdr) as usize];
            f.read_exact(&mut body)?;
            return Ok(body);
        }
        pos += size;
    }
    bail!("not an MP4/MOV file (no moov box)")
}

/// Open `path` and describe its first video track.
pub fn video_track(path: &Path) -> Result<VideoTrack> {
    let mut f = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let moov = read_moov(&mut f)?;
    for trak in boxes(&moov).into_iter().filter(|b| &b.kind == b"trak") {
        let Some(mdia) = child(trak.body, b"mdia") else { continue };
        let Some(hdlr) = child(mdia, b"hdlr") else { continue };
        if hdlr.get(8..12) != Some(b"vide") {
            continue;
        }
        return parse_video(trak.body, mdia).with_context(|| format!("reading {}", path.display()));
    }
    bail!("{} has no video track", path.display())
}

fn parse_video(trak: &[u8], mdia: &[u8]) -> Result<VideoTrack> {
    let mdhd = child(mdia, b"mdhd").context("no mdhd")?;
    let timescale = if mdhd[0] == 1 { u32_at(mdhd, 20) } else { u32_at(mdhd, 12) };
    let stbl = child(mdia, b"minf").and_then(|m| child(m, b"stbl")).context("no stbl")?;
    let stsd = child(stbl, b"stsd").context("no stsd")?;
    // sample entry: header (8 + 8 bytes of full box + count), then the visual entry
    let entry = boxes(stsd.get(8..).unwrap_or_default()).into_iter().next().context("empty stsd")?;
    let e = entry.body;
    let (width, height) = (u16_at(e, 24) as u32, u16_at(e, 26) as u32);
    let ext = e.get(78..).unwrap_or_default();
    let mut tr = VideoTrack { width, height, codec: entry.kind, timescale, nal_len: 4, sps: vec![], pps: vec![], matrix: None, samples: vec![] };
    if let Some(avcc) = child(ext, b"avcC") {
        tr.nal_len = (avcc.get(4).copied().unwrap_or(3) & 3) as usize + 1;
        let mut i = 5;
        let nsps = avcc.get(i).copied().unwrap_or(0) & 31;
        i += 1;
        for _ in 0..nsps {
            let n = u16_at(avcc, i) as usize;
            tr.sps.push(avcc.get(i + 2..i + 2 + n).context("bad avcC")?.to_vec());
            i += 2 + n;
        }
        let npps = avcc.get(i).copied().unwrap_or(0);
        i += 1;
        for _ in 0..npps {
            let n = u16_at(avcc, i) as usize;
            tr.pps.push(avcc.get(i + 2..i + 2 + n).context("bad avcC")?.to_vec());
            i += 2 + n;
        }
    }
    if let Some(colr) = child(ext, b"colr")
        && colr.get(0..4) == Some(b"nclx")
    {
        tr.matrix = Some(u16_at(colr, 8));
    }

    // sample tables
    let sizes: Vec<u32> = {
        let stsz = child(stbl, b"stsz").context("no stsz")?;
        let (fixed, n) = (u32_at(stsz, 4), u32_at(stsz, 8) as usize);
        if fixed != 0 { vec![fixed; n] } else { (0..n).map(|k| u32_at(stsz, 12 + 4 * k)).collect() }
    };
    let n = sizes.len();
    let chunk_offsets: Vec<u64> = if let Some(co) = child(stbl, b"stco") {
        (0..u32_at(co, 4) as usize).map(|k| u32_at(co, 8 + 4 * k) as u64).collect()
    } else {
        let co = child(stbl, b"co64").context("no chunk offsets")?;
        (0..u32_at(co, 4) as usize).map(|k| u64_at(co, 8 + 8 * k)).collect()
    };
    let stsc = child(stbl, b"stsc").context("no stsc")?;
    let runs: Vec<(u32, u32)> = (0..u32_at(stsc, 4) as usize).map(|k| (u32_at(stsc, 8 + 12 * k), u32_at(stsc, 12 + 12 * k))).collect();
    let mut offsets = Vec::with_capacity(n);
    'chunks: for (ci, &base) in chunk_offsets.iter().enumerate() {
        let c = ci as u32 + 1;
        let per = runs.iter().rev().find(|r| r.0 <= c).map_or(1, |r| r.1);
        let mut off = base;
        for _ in 0..per {
            if offsets.len() >= n {
                break 'chunks;
            }
            offsets.push(off);
            off += sizes[offsets.len() - 1] as u64;
        }
    }
    if offsets.len() < n {
        bail!("sample tables are inconsistent");
    }
    let stts = child(stbl, b"stts").context("no stts")?;
    let mut dts = Vec::with_capacity(n);
    let mut t = 0i64;
    for k in 0..u32_at(stts, 4) as usize {
        let (cnt, delta) = (u32_at(stts, 8 + 8 * k), u32_at(stts, 12 + 8 * k));
        for _ in 0..cnt {
            dts.push(t);
            t += delta as i64;
        }
    }
    dts.resize(n, t);
    let mut ctts = vec![0i64; n];
    if let Some(c) = child(stbl, b"ctts") {
        let v1 = c[0] == 1;
        let mut i = 0;
        for k in 0..u32_at(c, 4) as usize {
            let cnt = u32_at(c, 8 + 8 * k);
            let raw = u32_at(c, 12 + 8 * k);
            let off = if v1 { raw as i32 as i64 } else { raw as i64 };
            for _ in 0..cnt {
                if i < n {
                    ctts[i] = off;
                }
                i += 1;
            }
        }
    }
    let keys: Option<Vec<bool>> = child(stbl, b"stss").map(|s| {
        let mut v = vec![false; n];
        for k in 0..u32_at(s, 4) as usize {
            let i = u32_at(s, 8 + 4 * k) as usize;
            if i >= 1 && i <= n {
                v[i - 1] = true;
            }
        }
        v
    });
    // edit list: the media time shown at presentation time 0
    let shift = child(trak, b"edts").and_then(|e| child(e, b"elst")).map_or(0, |el| {
        let v1 = el[0] == 1;
        let entries = u32_at(el, 4) as usize;
        let mut i = 8;
        let mut first = 0i64;
        for _ in 0..entries {
            let mt = if v1 { u64_at(el, i + 8) as i64 } else { u32_at(el, i + 4) as i32 as i64 };
            if mt >= 0 {
                first = mt;
                break;
            }
            i += if v1 { 20 } else { 12 };
        }
        first
    });
    tr.samples = (0..n).map(|i| Sample { offset: offsets[i], size: sizes[i], dts: dts[i], pts: dts[i] + ctts[i] - shift, cts: dts[i] + ctts[i], key: keys.as_ref().is_none_or(|k| k[i]) }).collect();
    Ok(tr)
}

/// Reads sample data from a file.
pub struct Reader {
    f: File,
}

impl Reader {
    pub fn open(path: &Path) -> Result<Reader> {
        Ok(Reader { f: File::open(path).with_context(|| format!("opening {}", path.display()))? })
    }
    pub fn read(&mut self, s: &Sample) -> Result<Vec<u8>> {
        let mut buf = vec![0u8; s.size as usize];
        self.f.seek(SeekFrom::Start(s.offset))?;
        self.f.read_exact(&mut buf)?;
        Ok(buf)
    }
}
