"""Small synth + mixing toolkit for the CodeOps HQ intro sound styles (numpy/scipy only, no samples)."""
import sys, os
import numpy as np
from scipy.signal import lfilter, fftconvolve
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sound_intro import SR, nz, lp, hp, bp, norm, tt, swept, pan2, whoosh, key, soft_tick, mouse_click, tap  # noqa: F401

def mtof(m): return 440.0 * 2 ** ((m - 69) / 12)

# ------------------------------------------------------------------ oscillators
def saw(f, n, ph0=0.0):
    """Band-limited (polyBLEP) sawtooth. f: Hz, scalar or per-sample array."""
    f = np.broadcast_to(np.asarray(f, float), (n,)).astype(float)
    dt = f / SR
    ph = (ph0 + np.cumsum(dt)) % 1.0
    y = 2 * ph - 1
    m = ph < dt
    x = ph[m] / dt[m]; y[m] -= x + x - x * x - 1
    m = ph > 1 - dt
    x = (ph[m] - 1) / dt[m]; y[m] -= x * x + x + x + 1
    return y

def supersaw(f, n, voices=5, spread=0.010, seed=0):
    """Detuned saw stack, returns (L, R)."""
    r = np.random.default_rng(seed)
    det = np.linspace(-spread, spread, voices)
    L = np.zeros(n); R = np.zeros(n)
    for i, d in enumerate(det):
        v = saw(f * (1 + d), n, r.uniform())
        w = (i + 0.5) / voices                     # spread voices across the stereo field
        L += v * np.cos(w * np.pi / 2); R += v * np.sin(w * np.pi / 2)
    return L / voices * 1.6, R / voices * 1.6

# ------------------------------------------------------------------ filters
def _rbj_lp(f, q):
    w = 2 * np.pi * f / SR; c = np.cos(w); al = np.sin(w) / (2 * q)
    b = np.array([(1 - c) / 2, 1 - c, (1 - c) / 2]); a = np.array([1 + al, -2 * c, 1 - al])
    return b / a[0], a / a[0]

def tvf(x, fc, q=0.8, block=64):
    """Time-varying resonant low-pass (biquad, coefficients updated every `block` samples)."""
    fc = np.broadcast_to(np.asarray(fc, float), x.shape)
    y = np.empty_like(x); z = np.zeros(2)
    for i in range(0, len(x), block):
        b, a = _rbj_lp(float(np.clip(fc[i], 30, SR * 0.45)), q)
        y[i:i + block], z = lfilter(b, a, x[i:i + block], zi=z)
    return y

# ------------------------------------------------------------------ envelopes
def env_ar(n, a, rel_start, rel):
    """Linear attack a (s), sustain, release starting at rel_start (s) lasting rel (s)."""
    x = np.arange(n) / SR
    return np.minimum(1, x / max(a, 1e-4)) * np.clip(1 - (x - rel_start) / max(rel, 1e-4), 0, 1)

# ------------------------------------------------------------------ drums
def kick(f0=150, f1=47, tp=0.032, ta=0.30, click=0.25, dur=0.6, drive=1.6, seed=1):
    x = tt(dur); f = f1 + (f0 - f1) * np.exp(-x / tp)
    s = np.sin(2 * np.pi * np.cumsum(f) / SR) * np.exp(-x / ta) * np.minimum(1, x / 0.0015)
    s += click * norm(bp(nz(len(x), seed), 1500, 6000)) * np.exp(-x / 0.0025)
    return np.tanh(drive * s) / np.tanh(drive)

def snare(body=185, tone=0.5, tau_n=0.14, lo=1200, hi=7500, dur=0.5, seed=2):
    x = tt(dur)
    b = np.sin(2 * np.pi * body * x) * np.exp(-x / 0.05) + 0.5 * np.sin(2 * np.pi * body * 1.6 * x) * np.exp(-x / 0.03)
    n = norm(bp(nz(len(x), seed), lo, hi)) * np.exp(-x / tau_n)
    return norm(tone * b + n) * np.minimum(1, x / 0.001)

def clap(dur=0.45, seed=3):
    x = tt(dur); s = np.zeros(len(x)); base = norm(bp(nz(len(x), seed), 900, 5500))
    for k, d in enumerate([0.0, 0.009, 0.018]):
        i = int(d * SR); e = np.exp(-x[:len(x) - i] / 0.006)
        s[i:] += base[i:] * e * (0.8 if k < 2 else 1.0)
    i = int(0.018 * SR); s[i:] += 0.6 * base[i:] * np.exp(-x[:len(x) - i] / 0.12)
    return norm(s)

def hat(open_=False, dur=None, seed=4, bright=7000):
    dur = dur or (0.35 if open_ else 0.08); x = tt(dur)
    s = norm(hp(nz(len(x), seed), bright, 4)) * np.exp(-x / (0.12 if open_ else 0.022)) * np.minimum(1, x / 0.0008)
    return s

def crash(dur=3.0, tau=0.75, seed=5):
    x = tt(dur); out = []
    for s in (seed, seed + 1):
        c = norm(hp(nz(len(x), s), 3200, 2)) + 0.5 * norm(bp(nz(len(x), s + 10), 4500, 9000))
        out.append(norm(c) * np.exp(-x / tau) * np.minimum(1, x / 0.002))
    return out[0], out[1]

def boom(f0=62, f1=30, tp=0.12, ta=0.7, dur=2.5, noise=0.5, seed=6):
    x = tt(dur); f = f1 + (f0 - f1) * np.exp(-x / tp)
    s = np.sin(2 * np.pi * np.cumsum(f) / SR) * np.exp(-x / ta) * np.minimum(1, x / 0.003)
    s += noise * norm(lp(nz(len(x), seed), 260, 4)) * np.exp(-x / 0.18)
    s += 0.40 * norm(bp(nz(len(x), seed + 1), 120, 400)) * np.exp(-x / 0.09)
    s += 0.30 * norm(bp(nz(len(x), seed + 2), 400, 2500)) * np.exp(-x / 0.03)
    return np.tanh(1.4 * s) / np.tanh(1.4)

# ------------------------------------------------------------------ keys
def rhodes(f, dur, vel=1.0, rel=0.35):
    """FM electric piano note."""
    x = tt(dur)
    I = (1.6 * vel) * np.exp(-x / 0.35) + 0.22
    car = np.sin(2 * np.pi * f * x + I * np.sin(2 * np.pi * f * x))
    tine = 0.10 * vel * np.sin(2 * np.pi * f * 14.0 * x) * np.exp(-x / 0.025)
    env = np.minimum(1, x / 0.003) * np.exp(-x / 2.2) * np.clip((dur - x) / rel, 0, 1)
    return (car + tine) * env * vel

def pluck(f, dur, cut=3200, tau=0.10, seed=0):
    n = int(dur * SR); x = np.arange(n) / SR
    s = saw(f, n, np.random.default_rng(seed).uniform()) + 0.5 * saw(f * 1.005, n, 0.3)
    s = tvf(s, 250 + cut * np.exp(-x / 0.06), q=1.1, block=32)
    return s * np.exp(-x / tau) * np.minimum(1, x / 0.002) * np.clip((dur - x) / 0.01, 0, 1)

# ------------------------------------------------------------------ mixing
class Mix:
    def __init__(self, dur):
        self.n = int(round(dur * SR)); self.b = {}
    def bus(self, name):
        if name not in self.b: self.b[name] = [np.zeros(self.n), np.zeros(self.n)]
        return self.b[name]
    def add(self, name, start, l, r=None, gain=1.0, pan=0.0):
        if r is None: l, r = pan2(np.asarray(l), pan)
        B = self.bus(name); i = int(round(start * SR))
        if i < 0: l = l[-i:]; r = r[-i:]; i = 0
        k = min(len(l), self.n - i)
        if k <= 0: return
        B[0][i:i + k] += gain * l[:k]; B[1][i:i + k] += gain * r[:k]
    def get(self, name): return self.bus(name)

def ir(rt60=1.6, length=None, lo=200, hi=6000, pre=0.02, seed=900):
    length = length or rt60 * 1.4; x = tt(length); tau = rt60 / 6.91; out = []
    for s in (seed, seed + 1):
        h = nz(len(x), s) * np.exp(-x / tau)
        h = lp(hp(h, lo), hi); h = np.concatenate([np.zeros(int(pre * SR)), h])[:len(x)]
        out.append(h / np.sqrt(np.sum(h ** 2)))
    return out

def reverb(L, R, irLR, wet=0.3):
    n = len(L)
    return fftconvolve(L, irLR[0])[:n] * wet, fftconvolve(R, irLR[1])[:n] * wet

def ducker(n, hits, depth=0.55, tau=0.13, attack=0.004):
    """Sidechain-style gain envelope that dips at each time in `hits`."""
    g = np.ones(n); x = np.arange(n) / SR
    for h in hits:
        i = int(h * SR)
        if i >= n: continue
        k = x[i:] - h
        g[i:] = np.minimum(g[i:], 1 - depth * np.exp(-k / tau) * np.minimum(1, k / attack + 0.0001 * 0))
    return g

def fade_out(n, L, Fd=0.7):
    t = np.arange(n) / SR
    return np.sin(np.pi / 2 * np.clip((L - t) / Fd, 0, 1))

def common_ui(M, bus, keys_gain=0.30, click_gain=0.34, tick_gain=0.06, send_bus=None, send=0.2):
    """Typing 'CodeOps HQ', the click, and the tagline ticks, synced to the picture."""
    jr = np.random.default_rng(5)
    for k, ch in enumerate('CodeOps HQ'):
        st = 1.85 + 0.065 * (k + 0.5) - 0.012 + jr.uniform(-0.004, 0.004)
        s = key(200 + 7 * k, ch == ' '); g = keys_gain * (0.8 if ch == ' ' else jr.uniform(0.85, 1.1))
        M.add(bus, st, s, gain=g, pan=-0.15 + 0.3 * k / 10)
        if send_bus: M.add(send_bus, st, s, gain=g * send, pan=-0.15 + 0.3 * k / 10)
    M.add(bus, 2.55, mouse_click(301), gain=click_gain, pan=0.4)
    M.add(bus, 2.66, mouse_click(311, True), gain=click_gain * 0.5, pan=0.4)
    if send_bus: M.add(send_bus, 2.55, mouse_click(301), gain=click_gain * send, pan=0.4)
    T = 'Programming, Linux and DevOps'; jr = np.random.default_rng(9)
    for k, ch in enumerate(T):
        st = 5.35 + 0.85 / len(T) * (k + 0.5) - 0.004 + jr.uniform(-0.003, 0.003)
        M.add(bus, st, soft_tick(500 + 3 * k), gain=(tick_gain * 0.4 if ch == ' ' else tick_gain * jr.uniform(0.8, 1.2)),
              pan=-0.3 + 0.6 * k / len(T))
