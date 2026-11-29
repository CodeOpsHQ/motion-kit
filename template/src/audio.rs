// SPDX-License-Identifier: MIT
//! Sound for the outputs that carry it (the intro): 24-bit PCM buffers, FLAC decoding of the
//! embedded sound pieces (lossless) and WAV writing.
use anyhow::{Context, Result, bail};
use std::io::Write;
use std::path::Path;

/// Interleaved 24-bit PCM (each sample in an `i32`, range -2^23 .. 2^23-1).
#[derive(Clone, Debug, PartialEq)]
pub struct Audio {
    pub rate: u32,
    pub channels: u16,
    pub samples: Vec<i32>,
}

impl Audio {
    /// Length in sample frames (one sample per channel).
    pub fn frames(&self) -> usize {
        self.samples.len() / self.channels as usize
    }

    /// Decode a FLAC file (24-bit or less; shorter samples are scaled up to 24 bits).
    pub fn from_flac(data: &[u8]) -> Result<Audio> {
        let mut r = claxon::FlacReader::new(std::io::Cursor::new(data)).context("reading FLAC")?;
        let info = r.streaminfo();
        if info.bits_per_sample > 24 {
            bail!("FLAC with {} bits per sample is not supported", info.bits_per_sample);
        }
        let shift = 24 - info.bits_per_sample;
        let mut samples = Vec::with_capacity(info.samples.unwrap_or(0) as usize * info.channels as usize);
        for s in r.samples() {
            samples.push(s.context("decoding FLAC")? << shift);
        }
        Ok(Audio { rate: info.sample_rate, channels: info.channels as u16, samples })
    }

    /// Little-endian 24-bit bytes (the payload of a WAV `data` chunk or a QuickTime `lpcm` track).
    pub fn s24le(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.samples.len() * 3);
        for &s in &self.samples {
            out.extend_from_slice(&s.to_le_bytes()[..3]);
        }
        out
    }

    /// Write a WAV file: 24-bit (`bits` = 24) or 16-bit (rounded, clipped) PCM.
    pub fn write_wav(&self, path: &Path, bits: u16) -> Result<()> {
        let data: Vec<u8> = match bits {
            24 => self.s24le(),
            16 => self.samples.iter().flat_map(|&s| (((s + 128) >> 8).clamp(-32768, 32767) as i16).to_le_bytes()).collect(),
            _ => bail!("unsupported WAV bit depth {bits}"),
        };
        let block = self.channels as u32 * bits as u32 / 8;
        let mut f = std::io::BufWriter::new(std::fs::File::create(path).with_context(|| format!("creating {}", path.display()))?);
        f.write_all(b"RIFF")?;
        f.write_all(&(36 + data.len() as u32).to_le_bytes())?;
        f.write_all(b"WAVEfmt ")?;
        f.write_all(&16u32.to_le_bytes())?;
        f.write_all(&1u16.to_le_bytes())?; // PCM
        f.write_all(&self.channels.to_le_bytes())?;
        f.write_all(&self.rate.to_le_bytes())?;
        f.write_all(&(self.rate * block).to_le_bytes())?;
        f.write_all(&(block as u16).to_le_bytes())?;
        f.write_all(&bits.to_le_bytes())?;
        f.write_all(b"data")?;
        f.write_all(&(data.len() as u32).to_le_bytes())?;
        f.write_all(&data)?;
        f.flush()?;
        Ok(())
    }
}
