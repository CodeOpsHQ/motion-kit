#!/usr/bin/env python3
"""CodeOps HQ intro - sound design v2 (subtle, cinematic).

Every sound is synthesized here from noise and low sine tones (no samples, no third-party audio),
so it is safe to use commercially. No pitched blips, glides or sparkle tones: soft air, real-feeling
key clicks, a low cinematic hit with a room tail, and a dark, quiet bed that sits under a voiceover.

Usage
  python3 sound_intro.py --pieces DIR      write intro_A.wav (0-8.2 s), bed_loop_16s.wav (seamless), exit_whoosh.wav
  python3 sound_intro.py --full 12.5 out.wav   complete mix for an intro of any length (>= 7 s)
  python3 sound_intro.py --long 45 out.wav     build + bed with NO ending (cut it anywhere in your editor)
"""
import sys, os
import numpy as np
import soundfile as sf
from scipy.signal import stft, istft, butter, sosfilt, fftconvolve

SR = 48000
A_LEN = 8.2          # all one-shot sounds (and their reverb tails) live inside the first 8.2 s
LOOP = 16.0          # the bed repeats exactly every 16 s (same as the video hold loop)
EXIT_LEN = 0.62      # the exit whoosh ends exactly at the end of the intro
FADE = 0.7           # bed fade-out length at the end
GAIN = 1.4           # master gain before the soft clipper (tuned by measurement)

# ---------------------------------------------------------------- helpers
def nz(n, seed): return np.random.default_rng(seed).standard_normal(n)
def _f(x, kind, f, o): return sosfilt(butter(o, f, kind, fs=SR, output='sos'), x)
lp = lambda x, f, o=2: _f(x, 'low', f, o)
hp = lambda x, f, o=2: _f(x, 'high', f, o)
bp = lambda x, lo, hi, o=2: _f(x, 'band', [lo, hi], o)
norm = lambda x: x / (np.max(np.abs(x)) + 1e-12)
tt = lambda d: np.arange(int(round(d * SR))) / SR

def swept(dur, f0, f1, bw, seed, curve=1.0):
    """Noise through a soft band-pass whose centre glides f0 -> f1 (log-frequency Gaussian, bw in octaves)."""
    n = int(round(dur * SR)); x = nz(n + 2048, seed)
    f, tm, Z = stft(x, SR, nperseg=1024, noverlap=896)
    p = np.clip(tm / dur, 0, 1) ** curve
    fc = f0 * (f1 / f0) ** p
    m = np.exp(-0.5 * ((np.log2(np.maximum(f, 20.0))[:, None] - np.log2(fc)[None, :]) / bw) ** 2)
    m *= (f < 6500)[:, None] * 1.0 + (f >= 6500)[:, None] * np.exp(-(f[:, None] - 6500) / 1500)  # keep it soft on top
    _, y = istft(Z * m, SR, nperseg=1024, noverlap=896)
    return norm(y[:n])

def pan2(x, pan):
    pan = np.broadcast_to(pan, x.shape)
    return x * np.cos((pan + 1) * np.pi / 4), x * np.sin((pan + 1) * np.pi / 4)

class Bus:
    def __init__(self, n): self.L = np.zeros(n); self.R = np.zeros(n); self.sL = np.zeros(n); self.sR = np.zeros(n); self.n = n
    def add(self, start, l, r, gain=1.0, send=0.0):
        i = int(round(start * SR)); k = min(len(l), self.n - i)
        if k <= 0: return
        self.L[i:i+k] += gain * l[:k]; self.R[i:i+k] += gain * r[:k]
        self.sL[i:i+k] += gain * send * l[:k]; self.sR[i:i+k] += gain * send * r[:k]
    def mono(self, start, x, gain=1.0, pan=0.0, send=0.0):
        l, r = pan2(x, pan); self.add(start, l, r, gain, send)

def reverb_ir(seed_l=901, seed_r=902, rt60=1.5, length=2.2):
    x = tt(length); tau = rt60 / 6.91
    out = []
    for s in (seed_l, seed_r):
        ir = nz(len(x), s) * np.exp(-x / tau)
        ir = lp(hp(ir, 250), 5200)
        pre = int(0.018 * SR); ir = np.concatenate([np.zeros(pre), ir])[:len(x)]
        out.append(ir / np.sqrt(np.sum(ir ** 2)))
    return out

# ---------------------------------------------------------------- sound atoms
def key(seed, space=False):
    """One mechanical-keyboard keystroke: crisp top, short body, soft low 'thock', quiet key-up."""
    x = tt(0.14); r = np.random.default_rng(seed)
    top = norm(hp(nz(len(x), seed), 4200)) * np.exp(-x / 0.0011)
    body = norm(bp(nz(len(x), seed + 1), 1100, 3000)) * np.exp(-x / r.uniform(0.004, 0.007))
    thock = norm(lp(nz(len(x), seed + 2), 260 if space else 420, 4)) * np.exp(-x / (0.022 if space else 0.014))
    s = 0.28 * top + 0.55 * body + (0.75 if space else 0.55) * thock
    up = int(r.uniform(0.05, 0.075) * SR); up_len = len(x) - up
    s[up:] += 0.22 * (norm(bp(nz(up_len, seed + 3), 1500, 4500)) * np.exp(-x[:up_len] / 0.003))
    return norm(s)

def soft_tick(seed):
    x = tt(0.06)
    s = norm(bp(nz(len(x), seed), 2600, 7000)) * np.exp(-x / 0.0013) + 0.35 * norm(lp(nz(len(x), seed + 1), 700)) * np.exp(-x / 0.006)
    return norm(s)

def tap(seed):
    x = tt(0.12)
    return norm(norm(lp(nz(len(x), seed), 1400)) * np.exp(-x / 0.007) + 0.7 * norm(lp(nz(len(x), seed + 1), 260, 4)) * np.exp(-x / 0.02))

def mouse_click(seed, release=False):
    x = tt(0.12)
    thump = norm(lp(nz(len(x), seed), 180 if not release else 320, 4)) * np.exp(-x / (0.022 if not release else 0.012))
    clk = norm(bp(nz(len(x), seed + 1), 1600, 4800)) * np.exp(-x / 0.0025)
    return norm((0.9 if not release else 0.4) * thump + 0.5 * clk)

def whoosh(dur, f0, f1, seed, shape=1.5, peak=0.5, bw=1.0):
    """Soft air movement. peak = where in the duration it is loudest (0..1)."""
    x = tt(dur) / dur
    env = np.where(x < peak, np.sin(np.pi / 2 * x / peak), np.cos(np.pi / 2 * (x - peak) / (1 - peak))) ** shape
    return swept(dur, f0, f1, bw, seed) * env, swept(dur, f0 * 1.03, f1 * 0.97, bw, seed + 50) * env

def impact(seed):
    x = tt(2.0)
    f = 38 + 22 * np.exp(-x / 0.07)                                   # 60 -> 38 Hz: felt more than heard
    sub = np.sin(2 * np.pi * np.cumsum(f) / SR) * np.exp(-x / 0.55) * np.minimum(1, x / 0.003)
    thud = norm(lp(nz(len(x), seed), 150, 4)) * np.exp(-x / 0.13)
    body = norm(bp(nz(len(x), seed + 1), 280, 1400)) * np.exp(-x / 0.035)
    snap = norm(bp(nz(len(x), seed + 2), 2200, 8000)) * np.exp(-x / 0.0045)
    return 1.0 * sub + 0.55 * thud + 0.28 * body + 0.14 * snap, 0.55 * thud + 0.28 * body + 0.14 * snap

# ---------------------------------------------------------------- the bed (exactly periodic, 16 s)
def periodic_noise(seed, lo, hi, tilt=0.0):
    """16 s of noise shaped in the frequency domain, so tiling it is perfectly seamless."""
    n = int(LOOP * SR); X = np.fft.rfft(nz(n, seed)); f = np.fft.rfftfreq(n, 1 / SR)
    g = 1 / np.sqrt(1 + (lo / np.maximum(f, 1e-3)) ** 4) / np.sqrt(1 + (f / hi) ** 4)
    g *= (np.maximum(f, 20) / 100.0) ** (-tilt)
    y = np.fft.irfft(X * g, n)
    return y / np.sqrt(np.mean(y ** 2))

_PN = {}
def pn(key_, *a):
    if key_ not in _PN: _PN[key_] = periodic_noise(*a)
    return _PN[key_]

def bed(t0, n):
    """Room tone from t=0, dark drone + low air from the logo reveal (4.25 s). Pure function of absolute time."""
    t = t0 + np.arange(n) / SR
    idx = np.round(t * SR).astype(np.int64) % int(LOOP * SR)
    w = 2 * np.pi / LOOP
    L = np.zeros(n); R = np.zeros(n)
    # room tone: very low, dark air (always there so nothing sits in dead silence)
    room_env = np.clip(t / 1.0, 0, 1) ** 2
    L += 0.018 * room_env * pn('rl', 11, 60, 380, 0.3)[idx]
    R += 0.018 * room_env * pn('rr', 12, 60, 380, 0.3)[idx]
    # drone: open fifth on A (55 / 82.5 / 110 / 165 Hz). Every frequency is a multiple of 1/16 Hz -> exact 16 s period
    a = np.clip((t - 4.25) / 1.8, 0, 1); a = 0.5 - 0.5 * np.cos(np.pi * a)
    tones = [(55.0, 1.0, 0.0), (55.0625, 0.55, 1.3), (82.5, 0.50, 2.1), (82.4375, 0.30, 0.4),
             (110.0, 0.26, 4.0), (110.125, 0.16, 2.7), (165.0, 0.07, 5.1), (220.0, 0.03, 1.9)]
    for k, (f, amp, ph) in enumerate(tones):
        am = 1 + 0.22 * np.sin(w * (1 + k % 2) * t + ph)
        L += amp * am * np.sin(2 * np.pi * f * t + ph)
        R += amp * am * np.sin(2 * np.pi * f * t + ph + 0.9 + 0.3 * k)
    L *= 0.028 * a; R *= 0.028 * a
    # low 'breath' of air that slowly swells (8 s) - gives the hold some life without any notes
    br = 0.6 + 0.4 * np.sin(2 * w * t + 0.5)
    L += 0.0105 * a * br * pn('al', 21, 140, 900, 0.5)[idx]
    R += 0.0105 * a * (0.6 + 0.4 * np.sin(2 * w * t + 2.1)) * pn('ar', 22, 140, 900, 0.5)[idx]
    # faint high air, barely there
    L += 0.0035 * a * pn('hl', 31, 3000, 9000)[idx]; R += 0.0035 * a * pn('hr', 32, 3000, 9000)[idx]
    return L, R

# ---------------------------------------------------------------- one-shot FX (all inside the first A_LEN s)
def fx_build():
    n = int(round(A_LEN * SR)); B = Bus(n)
    B.mono(0.15, tap(101), gain=0.10, pan=-0.05, send=0.5)                                    # dot appears
    l, r = whoosh(0.50, 450, 1600, 111, shape=1.6, peak=0.55, bw=0.9); B.add(0.52, l, r, 0.10, 0.4)   # ring draws
    B.mono(1.05, soft_tick(121), gain=0.07, send=0.3)                                         # handle on
    l, r = whoosh(0.72, 380, 1300, 131, shape=1.5, peak=0.45)                                 # bar opens -> right
    pl, pr = pan2(l, np.linspace(-0.05, 0.45, len(l))); ql, qr = pan2(r, np.linspace(-0.05, 0.45, len(r)))
    B.add(1.08, pl + ql * 0.0, qr + pr * 0.0, 0.22, 0.35)
    Q = 'CodeOps HQ'; jr = np.random.default_rng(5)
    for k, ch in enumerate(Q):                                                                # typing the query
        st = 1.85 + 0.065 * (k + 0.5) - 0.012 + jr.uniform(-0.004, 0.004)
        B.mono(st, key(200 + 7 * k, ch == ' '), gain=(0.24 if ch == ' ' else jr.uniform(0.26, 0.34)),
               pan=-0.15 + 0.3 * k / len(Q), send=0.15)
    B.mono(2.55, mouse_click(301), gain=0.34, pan=0.4, send=0.25)                             # click (press)
    B.mono(2.66, mouse_click(311, True), gain=0.16, pan=0.4, send=0.25)                       # release
    x = tt(0.4); puff = norm(bp(nz(len(x), 321), 1500, 7000)) * np.minimum(1, x / 0.005) * np.exp(-x / 0.07)
    B.mono(2.70, puff, gain=0.05, pan=0.4, send=0.5)                                          # particles at the icon
    l, r = whoosh(0.75, 1300, 380, 331, shape=1.5, peak=0.4)                                  # bar collapses -> centre
    pl, _ = pan2(l, np.linspace(0.45, 0.0, len(l))); _, qr = pan2(r, np.linspace(0.45, 0.0, len(r)))
    B.add(3.22, pl, qr, 0.20, 0.35)
    d = 0.685; x = tt(d) / d; env = x ** 2.2; env[-int(0.004 * SR):] *= np.linspace(1, 0, int(0.004 * SR))
    low = norm(lp(nz(len(x), 341), 180, 4)) * x ** 3
    B.add(3.55, swept(d, 220, 2600, 1.1, 342) * env + 0.5 * low, swept(d, 230, 2500, 1.1, 343) * env + 0.5 * low, 0.30, 0.3)  # riser
    full, wet = impact(401)                                                                   # the hit (logo reveal)
    B.add(4.25, full, full, 0.62, 0.0); B.add(4.25, wet, wet, 0.0, 0.0)
    B.sL[int(4.25 * SR):int(4.25 * SR) + len(wet)] += 0.62 * 0.9 * wet[:n - int(4.25 * SR)]
    B.sR[int(4.25 * SR):int(4.25 * SR) + len(wet)] += 0.62 * 0.9 * wet[:n - int(4.25 * SR)]
    x = tt(1.2)
    air = lambda s: norm(bp(nz(len(x), s), 2000, 9000)) * np.minimum(1, x / 0.008) * np.exp(-x / 0.22)
    B.add(4.25, air(411), air(412), 0.05, 0.6)                                                # particle spray, as air
    l, r = whoosh(0.85, 1500, 500, 421, shape=1.8, peak=0.12, bw=1.2); B.add(4.50, l, r, 0.12, 0.5)   # ring expands
    T = 'Programming, Linux and DevOps'; jr = np.random.default_rng(9)
    for k, ch in enumerate(T):                                                                # tagline types out
        st = 5.35 + 0.85 / len(T) * (k + 0.5) - 0.004 + jr.uniform(-0.003, 0.003)
        B.mono(st, soft_tick(500 + 3 * k), gain=(0.025 if ch == ' ' else jr.uniform(0.05, 0.085)),
               pan=-0.3 + 0.6 * k / len(T), send=0.2)
    irL, irR = reverb_ir()
    wetL = fftconvolve(B.sL, irL)[:n] * 0.42; wetR = fftconvolve(B.sR, irR)[:n] * 0.42
    return B.L + wetL, B.R + wetR

def exit_whoosh():
    l, r = whoosh(EXIT_LEN, 1100, 320, 701, shape=1.3, peak=0.35, bw=1.1)
    lo = norm(lp(nz(len(l), 702), 200, 4)) * np.sin(np.pi * tt(EXIT_LEN) / EXIT_LEN) ** 2
    return 0.16 * (l + 0.35 * lo), 0.16 * (r + 0.35 * lo)

# ---------------------------------------------------------------- master (memoryless, so pieces join seamlessly)
def master(L, R):
    def sc(x):
        x = x * GAIN; k = 0.6; a = np.abs(x)
        y = np.where(a < k, a, k + (1 - k) * np.tanh((a - k) / (1 - k)))
        return np.sign(x) * y * 0.84
    return np.stack([sc(L), sc(R)], 1).astype(np.float32)

def write(path, st): sf.write(path, st, SR, subtype='PCM_24'); print('wrote', path, f'{len(st) / SR:.2f}s')

def pieces(d):
    os.makedirs(d, exist_ok=True)
    fL, fR = fx_build(); n = len(fL)
    bL, bR = bed(0.0, n)
    write(os.path.join(d, 'intro_A.wav'), master(fL + bL, fR + bR))
    m = int(LOOP * SR); bL, bR = bed(A_LEN, m)
    write(os.path.join(d, 'bed_loop_16s.wav'), master(bL, bR))
    l, r = exit_whoosh(); write(os.path.join(d, 'exit_whoosh.wav'), master(l, r))

def full(Lsec, out, ending=True):
    n = int(round(Lsec * SR)); fL, fR = fx_build()
    L = np.zeros(n); R = np.zeros(n); k = min(n, len(fL)); L[:k] += fL[:k]; R[:k] += fR[:k]
    bL, bR = bed(0.0, n)
    if ending:
        t = np.arange(n) / SR; g = np.sin(np.pi / 2 * np.clip((Lsec - t) / FADE, 0, 1))
        L = (L + bL) * g; R = (R + bR) * g
        el, er = exit_whoosh(); i = n - len(el); L[i:] += el; R[i:] += er
    else:
        L += bL; R += bR
    write(out, master(L, R))

if __name__ == '__main__':
    a = sys.argv[1:]
    if a[:1] == ['--pieces']: pieces(a[1])
    elif a[:1] == ['--full']: full(float(a[1]), a[2])
    elif a[:1] == ['--long']: full(float(a[1]), a[2], ending=False)
    else: print(__doc__)
