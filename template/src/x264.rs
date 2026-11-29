// SPDX-License-Identifier: MIT
//! The bundled x264 encoder (built by build.rs from vendor/, called through src/x264_shim.c).
use anyhow::{Result, bail};
use std::ffi::{CString, c_char, c_float, c_int, c_void};

unsafe extern "C" {
    fn mx_open(w: c_int, h: c_int, fps: c_int, crf: c_float, preset: *const c_char, threads: c_int) -> *mut c_void;
    fn mx_headers(e: *mut c_void, sps: *mut u8, sps_len: *mut c_int, pps: *mut u8, pps_len: *mut c_int) -> c_int;
    fn mx_encode(e: *mut c_void, yuv: *const u8, pts: i64, out: *mut *mut u8, opts: *mut i64, odts: *mut i64, key: *mut c_int) -> c_int;
    fn mx_delayed(e: *mut c_void) -> c_int;
    fn mx_close(e: *mut c_void);
}

/// One encoded access unit (length-prefixed NAL units, ready to be an MP4 sample).
pub struct Packet {
    pub data: Vec<u8>,
    pub pts: i64,
    pub dts: i64,
    pub key: bool,
}

pub struct Encoder {
    h: *mut c_void,
    frame_len: usize,
}

// x264 handles are used from one thread at a time (the writer thread).
unsafe impl Send for Encoder {}

impl Encoder {
    /// I420 input of `w` x `h` (even), constant `fps`, CRF quality, x264 preset name.
    pub fn open(w: u32, h: u32, fps: u32, crf: f32, preset: &str) -> Result<Encoder> {
        let p = CString::new(preset)?;
        let h_ = unsafe { mx_open(w as c_int, h as c_int, fps as c_int, crf, p.as_ptr(), 0) };
        if h_.is_null() {
            bail!("could not open the built-in x264 encoder ({w}x{h} @ {fps} fps)");
        }
        Ok(Encoder { h: h_, frame_len: (w * h + 2 * (w / 2) * (h / 2)) as usize })
    }

    /// (SPS, PPS) for the MP4 avcC box.
    pub fn headers(&mut self) -> Result<(Vec<u8>, Vec<u8>)> {
        let (mut sps, mut pps) = (vec![0u8; 256], vec![0u8; 256]);
        let (mut sl, mut pl) = (0, 0);
        if unsafe { mx_headers(self.h, sps.as_mut_ptr(), &mut sl, pps.as_mut_ptr(), &mut pl) } < 0 {
            bail!("x264: could not get SPS/PPS");
        }
        sps.truncate(sl as usize);
        pps.truncate(pl as usize);
        Ok((sps, pps))
    }

    fn call(&mut self, yuv: Option<&[u8]>, pts: i64) -> Result<Option<Packet>> {
        let (mut out, mut opts, mut odts, mut key) = (std::ptr::null_mut(), 0i64, 0i64, 0);
        let ptr = match yuv {
            Some(y) => {
                assert_eq!(y.len(), self.frame_len);
                y.as_ptr()
            }
            None => std::ptr::null(),
        };
        let n = unsafe { mx_encode(self.h, ptr, pts, &mut out, &mut opts, &mut odts, &mut key) };
        if n < 0 {
            bail!("x264 encode error");
        }
        if n == 0 {
            return Ok(None);
        }
        let data = unsafe { std::slice::from_raw_parts(out, n as usize) }.to_vec();
        Ok(Some(Packet { data, pts: opts, dts: odts, key: key != 0 }))
    }

    pub fn encode(&mut self, yuv: &[u8], pts: i64) -> Result<Option<Packet>> {
        self.call(Some(yuv), pts)
    }

    /// Next delayed frame after the last input, or None when done.
    pub fn flush(&mut self) -> Result<Option<Packet>> {
        if unsafe { mx_delayed(self.h) } == 0 {
            return Ok(None);
        }
        self.call(None, 0)
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        unsafe { mx_close(self.h) }
    }
}
