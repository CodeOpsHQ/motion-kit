"""Style A: Cinematic trailer. Tension build with hits on the big moments, reverse crash into a 'braaam' + boom
when the logo appears, dark pad under the hold."""
from synth import *

q16 = lambda f: np.round(f * 16) / 16          # frequencies on a 1/16 Hz grid -> the bed repeats every 16 s

def braam(dur=4.5):
    n = int(dur * SR); x = np.arange(n) / SR; L = np.zeros(n); R = np.zeros(n)
    for m, g in [(33, 1.0), (45, 0.8), (52, 0.55), (57, 0.40)]:
        l, r = supersaw(mtof(m), n, voices=3, spread=0.006, seed=m); L += g * l; R += g * r
    fc = 150 + 2400 * np.exp(-x / 0.6) * (1 - np.exp(-x / 0.035))
    L = tvf(L, fc, q=1.3); R = tvf(R, fc, q=1.3)
    env = np.minimum(1, x / 0.02) * (0.22 + 0.78 * np.exp(-x / 1.0)) * np.clip((dur - x) / 1.6, 0, 1)
    return np.tanh(1.8 * L * env) / 1.2, np.tanh(1.8 * R * env) / 1.2

def pad_bed(n):
    """Dark A-minor pad + sub, from the logo hit on. Pure function of absolute time."""
    t = np.arange(n) / SR; L = np.zeros(n); R = np.zeros(n)
    for m, g, ph in [(45, 1.0, 0.1), (52, 0.7, 0.5), (60, 0.45, 0.8)]:
        for d, pl, sd in [(-0.004, 0.25, 1), (0.0, 0.5, 2), (0.004, 0.75, 3)]:
            v = saw(q16(mtof(m) * (1 + d)), n, ph + 0.1 * sd)
            L += g * v * np.cos(pl * np.pi / 2); R += g * v * np.sin(pl * np.pi / 2)
    fc = 850 + 350 * np.sin(2 * np.pi * t / 8 + 1.0)
    L = tvf(L, fc, q=0.9); R = tvf(R, fc, q=0.9)
    sub = np.sin(2 * np.pi * 55.0 * t) * (0.8 + 0.2 * np.sin(2 * np.pi * t / 16))
    a = np.clip((t - 4.35) / 1.6, 0, 1); a = 0.5 - 0.5 * np.cos(np.pi * a)
    return a * (0.10 * L + 0.035 * sub), a * (0.10 * R + 0.035 * sub)

def exit_sound():
    cl, cr = crash(dur=0.9, tau=0.32, seed=61); el, er = cl[::-1] * 0.30, cr[::-1] * 0.30   # reverse crash into black
    wl2, wr2 = whoosh(0.9, 300, 1400, 701, shape=1.2, peak=0.9); el = el + 0.25 * wl2; er = er + 0.25 * wr2
    k = int(0.012 * SR); el[-k:] *= np.linspace(1, 0, k); er[-k:] *= np.linspace(1, 0, k)
    return el, er

def render(Ltot, ending=True):
    M = Mix(Ltot); n = M.n; t = np.arange(n) / SR
    # tension: low rumble + filtered A1 drone that swells up to the reveal
    sw = np.clip(t / 4.2, 0, 1) ** 1.6 * (t < 4.25) + (t >= 4.25) * np.exp(-np.maximum(t - 4.25, 0) / 0.3)
    rum = [norm(lp(hp(nz(n, s), 50), 260, 4)) for s in (31, 32)]
    dr = saw(55.0, n) + 0.7 * saw(110.0, n, 0.3); dr = tvf(dr, 180 + 900 * np.clip(t / 4.2, 0, 1) ** 2, q=1.1)
    M.add('mus', 0, (0.16 * rum[0] + 0.20 * dr) * sw, (0.16 * rum[1] + 0.20 * dr) * sw)
    # trailer hits on the big beats of the build
    for st, g in [(0.15, 0.50), (1.15, 0.80), (2.55, 0.95)]:
        b = boom(f0=70, f1=42, tp=0.06, ta=0.35, dur=1.4, noise=0.35, seed=int(st * 100))
        M.add('mus', st, b, gain=g); M.add('send', st, b, gain=g * 0.5)
    # air movement
    l, r = whoosh(0.55, 400, 1500, 111, shape=1.4, peak=0.5); M.add('fx', 0.50, l, r, gain=0.30); M.add('send', 0.50, l, r, gain=0.15)
    l, r = whoosh(0.85, 260, 1150, 131, shape=1.3, peak=0.45); M.add('fx', 1.06, l, r, gain=0.75); M.add('send', 1.06, l, r, gain=0.25)
    l, r = whoosh(0.85, 1150, 260, 331, shape=1.3, peak=0.4); M.add('fx', 3.20, l, r, gain=0.70); M.add('send', 3.20, l, r, gain=0.25)
    common_ui(M, 'fx', keys_gain=0.55, click_gain=0.60, tick_gain=0.12, send_bus='send', send=0.35)
    # reverse crash + riser into the reveal, cut just before the hit
    cl, cr = crash(dur=1.25, tau=0.45, seed=41); rl, rr = cl[::-1].copy(), cr[::-1].copy()
    d = 1.25; x = tt(d) / d; ris = (swept(d, 180, 3200, 1.1, 342) * x ** 2.5)
    low = norm(lp(nz(len(x), 343), 160, 4)) * x ** 3
    k = int(0.006 * SR); fade = np.ones(len(x)); fade[-k:] = np.linspace(1, 0, k)
    M.add('fx', 4.24 - d, (0.55 * rl + 0.35 * ris + 0.45 * low) * fade, (0.55 * rr + 0.35 * ris + 0.45 * low) * fade, gain=0.75)
    # the reveal: braaam + boom + crash
    bl, br = braam(); M.add('mus', 4.25, bl, br, gain=0.62); M.add('send', 4.25, bl, br, gain=0.30)
    b = boom(f0=64, f1=29, tp=0.10, ta=0.9, dur=3.0, noise=0.6, seed=401); M.add('mus', 4.25, b, gain=0.95); M.add('send', 4.25, b, gain=0.4)
    cl, cr = crash(dur=3.0, tau=0.9, seed=51); M.add('fx', 4.25, cl, cr, gain=0.16); M.add('send', 4.25, cl, cr, gain=0.12)
    l, r = whoosh(0.9, 1600, 450, 421, shape=1.8, peak=0.12, bw=1.2); M.add('fx', 4.48, l, r, gain=0.20); M.add('send', 4.48, l, r, gain=0.15)
    # the bed under the hold
    pl, pr = pad_bed(n); M.add('bed', 0, pl, pr)
    # mix
    S = M.get('send'); wl, wr = reverb(S[0], S[1], ir(rt60=2.8, length=4.0, lo=120, hi=5000), wet=0.55)
    L = M.get('fx')[0] + M.get('mus')[0] + wl; R = M.get('fx')[1] + M.get('mus')[1] + wr
    bl_, br_ = M.get('bed')
    if ending:
        g = fade_out(n, Ltot, 0.7); L = (L + bl_) * g; R = (R + br_) * g
        el, er = exit_sound(); L[n - len(el):] += el; R[n - len(er):] += er
    else:
        L = L + bl_; R = R + br_
    return L, R
