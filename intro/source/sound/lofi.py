"""Style C: Lo-fi chill, 90 BPM swing. Electric-piano chords, vinyl crackle and close-mic typing while the
search plays out, reversed chord swell into the logo, then the beat drops in (4.25 s) and grooves under the hold."""
from synth import *

B = 60 / 90; BAR = 4 * B; DROP = 4.25; SW = 0.60          # 6 bars = exactly 16 s
CH = {'Am9': [45, 52, 55, 59, 60, 64], 'Dm9': [50, 53, 57, 60, 64]}
ROOT = {'Am9': 33, 'Dm9': 38}

def chord(name, dur, vel=0.7, seed=0, top_only=False):
    r = np.random.default_rng(seed); notes = CH[name][2:] if top_only else CH[name]
    n = int((dur + 0.4) * SR); out = np.zeros(n)
    for i, m in enumerate(notes):
        off = int((0.018 * i + r.uniform(0, 0.006)) * SR)
        s = rhodes(mtof(m), dur + 0.4 - off / SR, vel=vel * r.uniform(0.85, 1.05) * (0.8 if m < 50 else 1.0))
        out[off:off + len(s)] += s
    return out / len(notes) * 2.2

def vinyl(n, seed=77):
    """Crackle + hiss, built on a 16 s cycle."""
    P = int(16 * SR); r = np.random.default_rng(seed); c = np.zeros(P)
    idx = r.integers(0, P - 8, int(16 * 22)); amp = r.exponential(1.0, len(idx)) * r.choice([-1, 1], len(idx))
    c[idx] = amp; c = hp(c, 1800); c = c / (np.abs(c).max() + 1e-9)
    hiss = np.real(np.fft.irfft(np.fft.rfft(nz(P, seed + 1)) * (np.fft.rfftfreq(P, 1 / SR) > 1500) * (np.fft.rfftfreq(P, 1 / SR) < 7000), P))
    hiss /= np.sqrt(np.mean(hiss ** 2))
    v = 0.55 * c + 0.035 * hiss
    reps = int(np.ceil(n / P)) + 1
    return np.tile(v, reps)[:n]

def pos(bar_start, p):                                       # 8th-note position p (0..7) with swing
    return bar_start + (p // 2) * B + (p % 2) * SW * B

def exit_sound():
    l, r = whoosh(0.7, 900, 260, 701, shape=1.3, peak=0.35)
    return 0.12 * l, 0.12 * r

def render(Ltot, ending=True):
    M = Mix(Ltot); n = M.n; t = np.arange(n) / SR
    nbars = int(np.ceil((Ltot - DROP) / BAR)) + 1
    # vinyl from the start (needle drop at 0.08)
    v = vinyl(n) * np.clip((t - 0.08) / 0.05, 0, 1); M.add('lofi', 0, 0.11 * v, 0.11 * np.roll(v, 2400))
    nd = norm(lp(nz(int(0.3 * SR), 9), 300, 4)) * np.exp(-tt(0.3) / 0.05); M.add('lofi', 0.08, nd, gain=0.25)
    # keys before the beat: Am9 on the dot, Dm9 on the bar line
    M.add('keys', 0.18, chord('Am9', 1.5, 0.65, seed=1), gain=0.42)
    M.add('keys', DROP - BAR, chord('Dm9', 2.2, 0.62, seed=2), gain=0.40)
    # reversed chord swelling into the beat
    rc = chord('Am9', 1.0, 0.8, seed=3); x = np.arange(len(rc)) / SR
    rc = rc * np.exp(-x / 0.6); rv = rc[::-1].copy(); k = int(0.01 * SR); rv[-k:] *= np.linspace(1, 0, k)
    M.add('keys', DROP - len(rv) / SR - 0.01, rv, gain=0.55)
    # close-mic typing, click, soft air (the 'coding' part)
    common_ui(M, 'fx', keys_gain=0.48, click_gain=0.42, tick_gain=0.11)
    l, r = whoosh(0.8, 280, 1000, 131, shape=1.4, peak=0.45); M.add('fx', 1.06, l, r, gain=0.20)
    l, r = whoosh(0.8, 1000, 280, 331, shape=1.4, peak=0.4); M.add('fx', 3.20, l, r, gain=0.16)
    # ---------------- the beat (from 4.25)
    for j in range(nbars):
        bs = DROP + j * BAR; cname = 'Am9' if j % 2 == 0 else 'Dm9'; lj = j % 6
        if bs >= Ltot: break
        M.add('keys', bs, chord(cname, BAR * 0.62, 0.70, seed=10 + lj), gain=0.52)
        M.add('keys', pos(bs, 5), chord(cname, B * 1.2, 0.45, seed=20 + lj, top_only=True), gain=0.38)
        for p in (0, 3, 4):
            M.add('drums', pos(bs, p), kick(f0=110, f1=47, tp=0.04, ta=0.24, click=0.08, drive=1.3, seed=30 + lj), gain=0.80 if p == 0 else 0.62)
        for p in (2, 6):
            sn = snare(body=180, tone=0.6, tau_n=0.13, lo=900, hi=5200, seed=40 + lj * 2 + p)
            M.add('drums', pos(bs, p) + 0.012, sn, gain=0.40); M.add('send', pos(bs, p) + 0.012, sn, gain=0.22)
        hr = np.random.default_rng(50 + lj)
        for p in range(8):
            M.add('drums', pos(bs, p), hat(seed=60 + lj * 8 + p, bright=6500, dur=0.06), gain=(0.12 if p % 2 == 0 else 0.08) * hr.uniform(0.8, 1.1), pan=0.2)
        f = mtof(ROOT[cname])
        for p, dl in [(0, 1.3 * B), (3, 0.45 * B), (4, 1.6 * B)]:
            nb = int(dl * SR); xb = np.arange(nb) / SR
            bass = (np.sin(2 * np.pi * f * xb) + 0.25 * np.sin(4 * np.pi * f * xb)) * np.minimum(1, xb / 0.008) * np.clip((dl - xb) / 0.05, 0, 1)
            M.add('bass', pos(bs, p), np.tanh(1.4 * bass), gain=0.21)
    # keys: gentle stereo tremolo (3 Hz) + room
    K = M.get('keys'); trem = 0.18 * np.sin(2 * np.pi * 3.0 * t); K[0] *= (1 + trem); K[1] *= (1 - trem)
    M.add('send', 0, K[0], K[1], gain=0.25)
    S = M.get('send'); wl, wr = reverb(S[0], S[1], ir(rt60=1.3, lo=250, hi=5000), wet=0.40)
    mus = [M.get('keys')[i] + M.get('drums')[i] + M.get('bass')[i] + [wl, wr][i] for i in (0, 1)]
    # the lo-fi treatment: dark top, a little tape saturation
    mus = [np.tanh(1.3 * lp(hp(x, 40), 6000)) / 1.3 for x in mus]
    L = mus[0] + M.get('lofi')[0] + M.get('fx')[0]; R = mus[1] + M.get('lofi')[1] + M.get('fx')[1]
    if ending:
        gg = fade_out(n, Ltot, 0.8); L *= gg; R *= gg
        l, r = exit_sound(); L[n - len(l):] += l; R[n - len(r):] += r
    return L, R
