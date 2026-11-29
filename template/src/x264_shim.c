/* SPDX-License-Identifier: MIT */
/* Minimal C shim over x264 so the Rust side needs no knowledge of x264's struct layouts.
 * Settings match the ffmpeg command used for MP4 output: preset, CRF, High profile, BT.601
 * (bt470bg) limited-range VUI, MP4-style length-prefixed NAL units, SPS/PPS kept out of band. */
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <x264.h>

typedef struct {
    x264_t *h;
    int w, hgt;
} mx_enc;

void *mx_open(int w, int h, int fps, float crf, const char *preset, int threads) {
    x264_param_t p;
    if (x264_param_default_preset(&p, preset, NULL) < 0) return NULL;
    p.i_width = w;
    p.i_height = h;
    p.i_csp = X264_CSP_I420;
    p.i_fps_num = fps;
    p.i_fps_den = 1;
    p.i_timebase_num = 1;
    p.i_timebase_den = fps;
    p.b_vfr_input = 0;
    p.i_threads = threads; /* 0 = auto */
    p.rc.i_rc_method = X264_RC_CRF;
    p.rc.f_rf_constant = crf;
    p.b_annexb = 0;          /* 4-byte length prefixes (MP4) */
    p.b_repeat_headers = 0;  /* SPS/PPS go into the avcC box */
    p.vui.i_colmatrix = 5;   /* bt470bg (BT.601) */
    p.vui.b_fullrange = 0;   /* limited (tv) range */
    p.i_log_level = X264_LOG_ERROR;
    if (x264_param_apply_profile(&p, "high") < 0) return NULL;
    mx_enc *e = calloc(1, sizeof(mx_enc));
    if (!e) return NULL;
    e->h = x264_encoder_open(&p);
    if (!e->h) { free(e); return NULL; }
    e->w = w;
    e->hgt = h;
    return e;
}

/* Copy SPS and PPS (without length prefix) into the caller's buffers (each at least 256 bytes). */
int mx_headers(void *ve, uint8_t *sps, int *sps_len, uint8_t *pps, int *pps_len) {
    mx_enc *e = ve;
    x264_nal_t *nals;
    int n;
    if (x264_encoder_headers(e->h, &nals, &n) < 0) return -1;
    *sps_len = *pps_len = 0;
    for (int i = 0; i < n; i++) {
        int len = nals[i].i_payload - 4;
        if (len <= 0 || len > 256) continue;
        if (nals[i].i_type == NAL_SPS) { memcpy(sps, nals[i].p_payload + 4, len); *sps_len = len; }
        if (nals[i].i_type == NAL_PPS) { memcpy(pps, nals[i].p_payload + 4, len); *pps_len = len; }
    }
    return (*sps_len > 0 && *pps_len > 0) ? 0 : -1;
}

/* Encode one I420 frame (yuv == NULL flushes delayed frames). Returns the byte size of the
 * output access unit (0 if none yet, <0 on error); *out points into x264's buffer. */
int mx_encode(void *ve, const uint8_t *yuv, int64_t pts, uint8_t **out, int64_t *opts, int64_t *odts, int *key) {
    mx_enc *e = ve;
    x264_picture_t in, outp;
    x264_nal_t *nals;
    int n;
    x264_picture_init(&outp);
    int size;
    if (yuv) {
        x264_picture_init(&in);
        in.img.i_csp = X264_CSP_I420;
        in.img.i_plane = 3;
        in.img.plane[0] = (uint8_t *)yuv;
        in.img.plane[1] = (uint8_t *)yuv + e->w * e->hgt;
        in.img.plane[2] = (uint8_t *)yuv + e->w * e->hgt + (e->w / 2) * (e->hgt / 2);
        in.img.i_stride[0] = e->w;
        in.img.i_stride[1] = e->w / 2;
        in.img.i_stride[2] = e->w / 2;
        in.i_pts = pts;
        size = x264_encoder_encode(e->h, &nals, &n, &in, &outp);
    } else {
        size = x264_encoder_encode(e->h, &nals, &n, NULL, &outp);
    }
    if (size <= 0) return size;
    *out = nals[0].p_payload; /* NAL payloads are contiguous */
    *opts = outp.i_pts;
    *odts = outp.i_dts;
    *key = outp.b_keyframe;
    return size;
}

int mx_delayed(void *ve) {
    mx_enc *e = ve;
    return x264_encoder_delayed_frames(e->h);
}

void mx_close(void *ve) {
    mx_enc *e = ve;
    if (!e) return;
    x264_encoder_close(e->h);
    free(e);
}
