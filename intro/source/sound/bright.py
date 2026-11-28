"""Sound 2: 'Bright' - the first sound made for the search-bar intro (UI blips, sparkle, A-major pad).
Same events as before; the pad now sustains on a 16 s cycle so the hold can be any length."""
import numpy as np
from scipy.signal import stft, istft, butter, sosfilt
from synth import SR

q16 = lambda f: np.round(f * 16) / 16

def swept_noise(dur, f0, f1, bw=0.5, seed=0):
    n = int(dur * SR); x = np.random.default_rng(seed).standard_normal(n)
    f, tt, Z = stft(x, SR, nperseg=1024, noverlap=768)
    fc = f0 * (f1 / f0) ** np.clip(tt / dur, 0, 1)
    mask = np.exp(-0.5 * ((np.log2(np.maximum(f, 1.0))[:, None] - np.log2(fc)[None, :]) / bw) ** 2)
    _, y = istft(Z * mask, SR, nperseg=1024, noverlap=768); y = y[:n]
    return y / (np.max(np.abs(y)) + 1e-9)

lp = lambda x, fc: sosfilt(butter(4, fc, 'low', fs=SR, output='sos'), x)
hp = lambda x, fc: sosfilt(butter(4, fc, 'high', fs=SR, output='sos'), x)

def render(Ltot, ending=False):
    N = int(round(Ltot * SR)); rng = np.random.default_rng(21)
    L = np.zeros(N); R = np.zeros(N)

    def place(sig=None, start=0.0, gain=1.0, pan=0.0, left=None, right=None):
        i = int(start * SR)
        if left is not None:
            n = min(len(left), N - i); L[i:i+n] += gain * left[:n]; R[i:i+n] += gain * right[:n]; return
        n = min(len(sig), N - i); gl = np.cos((pan + 1) * np.pi / 4); gr = np.sin((pan + 1) * np.pi / 4)
        L[i:i+n] += gain * gl * sig[:n]; R[i:i+n] += gain * gr * sig[:n]

    def tone_glide(dur, f0, f1, tau, att=0.004):
        n = int(dur * SR); x = np.arange(n) / SR
        f = f0 * (f1 / f0) ** np.clip(x / dur, 0, 1)
        return np.sin(2 * np.pi * np.cumsum(f) / SR) * np.exp(-x / tau) * np.minimum(1, x / att)
    def click(gain_hi=1.0):
        n = int(0.05 * SR); x = np.arange(n) / SR
        return hp(rng.standard_normal(n), 2500) * np.exp(-x / 0.004) * gain_hi + np.sin(2 * np.pi * rng.uniform(1800, 2600) * x) * np.exp(-x / 0.012) * 0.4
    def shimmer(dur, tau, pan0=-0.5, pan1=0.5):
        n = int(dur * SR); x = np.arange(n) / SR
        s = sum(np.sin(2 * np.pi * f * (1 + 0.03 * x) * x) * a for f, a in [(2637, 1.0), (3951, 0.7), (5274, 0.45), (7902, 0.2)])
        s *= np.minimum(1, x / 0.01) * np.exp(-x / tau) * (0.8 + 0.2 * np.sin(2 * np.pi * 11 * x))
        pan = pan0 + (pan1 - pan0) * np.clip(x / dur, 0, 1)
        return s * np.cos((pan + 1) * np.pi / 4), s * np.sin((pan + 1) * np.pi / 4)

    place(tone_glide(0.3, 1100, 1300, 0.08), 0.15, gain=0.16)
    place(tone_glide(0.45, 500, 1500, 0.35, att=0.05) * np.sin(np.pi * np.clip(np.arange(int(0.45*SR))/SR/0.45, 0, 1)), 0.55, gain=0.10)
    place(swept_noise(0.4, 800, 3000, 0.4, 1) * np.sin(np.pi * np.linspace(0, 1, int(0.4*SR))), 0.55, gain=0.12)
    place(click(0.8), 1.05, gain=0.30)
    d = 0.62; n = int(d * SR); x = np.arange(n) / SR; bell = np.sin(np.pi * x / d) ** 1.5
    sw = swept_noise(d, 700, 2600, 0.45, 2) * bell; pan = 0.0 + 0.6 * x / d
    place(start=1.13, gain=0.55, left=sw * np.cos((pan + 1) * np.pi / 4), right=sw * np.sin((pan + 1) * np.pi / 4))
    Q = 'CodeOps HQ'
    for k, ch in enumerate(Q):
        place(click(), 1.85 + 0.65 * (k + 1) / len(Q) - 0.01, gain=(0.12 if ch == ' ' else rng.uniform(0.24, 0.32)), pan=rng.uniform(-0.2, 0.2))
    pr_ = tone_glide(0.12, 320, 200, 0.03); ck_ = click(0.6); pr_[:len(ck_)] += ck_ * 0.5
    place(pr_, 2.55, gain=0.35, pan=0.45)
    place(tone_glide(0.35, 700, 1400, 0.10), 2.66, gain=0.22, pan=0.45)
    l, r = shimmer(0.8, 0.22, 0.2, 0.7); place(start=2.70, gain=0.09, left=l, right=r)
    d = 0.7; n = int(d * SR); x = np.arange(n) / SR; bell = np.sin(np.pi * x / d) ** 1.5
    sw = swept_noise(d, 2600, 600, 0.45, 3) * bell; pan = 0.6 - 0.6 * x / d
    place(start=3.25, gain=0.5, left=sw * np.cos((pan + 1) * np.pi / 4), right=sw * np.sin((pan + 1) * np.pi / 4))
    d = 0.36; n = int(d * SR); x = np.arange(n) / SR; ramp = (x / d) ** 2
    place(start=3.90, gain=0.55, left=swept_noise(d, 300, 3500, 0.5, 4) * ramp + tone_glide(d, 200, 600, 9, 0.2) * ramp * 0.3,
          right=swept_noise(d, 310, 3600, 0.5, 5) * ramp + tone_glide(d, 200, 600, 9, 0.2) * ramp * 0.3)
    n = int(1.6 * SR); x = np.arange(n) / SR
    fsub = 72 * (38 / 72) ** np.clip(x / 0.55, 0, 1)
    imp = (np.sin(2*np.pi*np.cumsum(fsub)/SR) * np.exp(-x/0.33) * 0.62 + np.sin(2*np.pi*125*x) * np.exp(-x/0.07) * 0.6
           + np.sin(2*np.pi*210*x) * np.exp(-x/0.05) * 0.35 + lp(rng.standard_normal(n), 900) * np.exp(-x/0.09) * 0.45
           + hp(rng.standard_normal(n), 1800) * np.exp(-x/0.012) * 0.4)
    place(start=4.25, gain=0.95, left=imp + lp(rng.standard_normal(n), 3500) * np.exp(-x/0.55) * 0.18,
          right=imp + lp(rng.standard_normal(n), 3400) * np.exp(-x/0.55) * 0.18)
    l, r = shimmer(1.4, 0.38, -0.7, 0.7); place(start=4.27, gain=0.12, left=l, right=r)
    d = 0.7; n = int(d * SR); x = np.arange(n) / SR
    place(start=4.55, gain=0.28, left=swept_noise(d, 2400, 900, 0.6, 6) * np.exp(-x/0.25) * np.minimum(1, x/0.05),
          right=swept_noise(d, 2300, 950, 0.6, 7) * np.exp(-x/0.25) * np.minimum(1, x/0.05))
    T = 'Programming, Linux and DevOps'
    for k, ch in enumerate(T):
        place(click(), 5.35 + 0.85 * (k + 1) / len(T) - 0.01, gain=(0.08 if ch == ' ' else rng.uniform(0.15, 0.20)), pan=rng.uniform(-0.25, 0.25))
    # pad from 4.25 (A major add9), now sustained on a 16 s cycle
    n = N - int(4.25 * SR); x = np.arange(n) / SR; ta = x + 4.25
    chord = [(110.0, 1.0), (164.81, 0.8), (220.0, 0.6), (277.18, 0.45), (329.63, 0.35), (493.88, 0.18)]
    pl = sum(a * (np.sin(2*np.pi*q16(f*0.998)*ta) + 0.25*np.sin(2*np.pi*q16(2*f)*ta)) for f, a in chord)
    pr = sum(a * (np.sin(2*np.pi*q16(f*1.002)*ta + 0.7) + 0.25*np.sin(2*np.pi*q16(2*f)*ta + 0.3)) for f, a in chord)
    pe = np.minimum(1, x / 0.9) ** 2 * (0.9 + 0.1 * np.sin(2*np.pi*0.625*ta))
    place(start=4.25, gain=0.06, left=lp(pl * pe, 1800), right=lp(pr * pe, 1800))
    mix = np.tanh(np.stack([L, R], 1) * 1.15) / np.tanh(1.15)
    return mix[:, 0], mix[:, 1]

def exit_sound():
    d = 0.55; n = int(d * SR); x = np.arange(n) / SR; bell = np.sin(np.pi * x / d) ** 2
    l = 0.28 * swept_noise(d, 2600, 400, 0.5, 8) * bell; r = 0.28 * swept_noise(d, 2500, 420, 0.5, 9) * bell
    return np.tanh(l * 1.15) / np.tanh(1.15), np.tanh(r * 1.15) / np.tanh(1.15)
