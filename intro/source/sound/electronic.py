"""Style B: Electronic beat, 120 BPM in A minor. Filtered arp + build while the search plays out,
snare roll into a DROP exactly when the logo appears (4.25 s), Am-F-C-G groove under the hold."""
from synth import *

BEAT = 0.5; OFF = 0.25; BAR = 2.0                    # beats at 0.25 + 0.5k  ->  the drop bar starts at 4.25
DROP = 4.25
CH = {'Am': [57, 60, 64], 'F': [57, 60, 65], 'C': [55, 60, 64], 'G': [55, 59, 62]}
ROOT = {'Am': 45, 'F': 41, 'C': 48, 'G': 43}
ARP = {'Am': [57, 60, 64, 69], 'F': [53, 57, 60, 65], 'G': [55, 59, 62, 67], 'C': [55, 60, 64, 67]}
PROG = ['Am', 'F', 'C', 'G']
STEPS = [0, 1, 2, 3, 1, 2, 3, 2]

def exit_sound():
    cl, cr = crash(dur=0.9, tau=0.32, seed=61); el, er = cl[::-1] * 0.22, cr[::-1] * 0.22
    k = int(0.012 * SR); el[-k:] *= np.linspace(1, 0, k); er[-k:] *= np.linspace(1, 0, k)
    return el, er

def render(Ltot, ending=True):
    M = Mix(Ltot); n = M.n; t = np.arange(n) / SR
    nbars = int(np.ceil((Ltot - DROP) / BAR)) + 1
    # ---------------- intro build (bars at 0.25 and 2.25)
    for s in range(32):
        st = OFF + s * 0.125
        chord = 'Am' if st < 2.25 else ('F' if st < 3.25 else 'G')
        m = ARP[chord][STEPS[s % 8]]
        cut = 900 + 3900 * (st / 4.2) ** 1.6
        g = 0.30 + 0.04 * (st / 4.2)
        p = pluck(mtof(m), 0.14, cut=cut, tau=0.09, seed=s)
        M.add('mus', st, p, gain=g, pan=(0.25 if s % 2 else -0.25)); M.add('send', st, p, gain=g * 0.5)
    # sub swell under the build
    sub = np.sin(2 * np.pi * 55.0 * t) * np.clip((t - 0.25) / 3.9, 0, 1) ** 2 * (t < DROP - 0.25)
    M.add('mus', 0, 0.10 * sub, 0.10 * sub)
    for st in [2.25, 2.75, 3.25, 3.75]:
        M.add('drums', st, kick(f0=140, ta=0.22), gain=0.55)
    for s in range(16):                                             # hats in bar 2, getting louder
        st = 2.25 + s * 0.125; M.add('drums', st, hat(seed=60 + s), gain=0.05 + 0.10 * s / 16, pan=0.2)
    roll = [3.25, 3.5, 3.75, 3.875, 4.0, 4.0625, 4.125, 4.1875]       # snare roll into the drop
    for k, st in enumerate(roll):
        sn = snare(seed=70 + k, tau_n=0.09); g = 0.18 + 0.32 * k / len(roll)
        M.add('drums', st, sn, gain=g); M.add('send', st, sn, gain=g * 0.4)
    d = 1.0; x = tt(d) / d
    M.add('fx', DROP - d - 0.008, swept(d, 300, 6500, 1.0, 81) * x ** 2.2, swept(d, 320, 6200, 1.0, 82) * x ** 2.2, gain=0.30)
    common_ui(M, 'fx', keys_gain=0.32, click_gain=0.40, tick_gain=0.10)
    l, r = whoosh(0.8, 300, 1200, 131, shape=1.4, peak=0.45); M.add('fx', 1.06, l, r, gain=0.40)
    l, r = whoosh(0.8, 1200, 300, 331, shape=1.4, peak=0.4); M.add('fx', 3.20, l, r, gain=0.30)
    # ---------------- the drop (4.25) and the groove
    cl, cr = crash(dur=3.0, tau=0.8, seed=51); M.add('drums', DROP, cl, cr, gain=0.30); M.add('send', DROP, cl, cr, gain=0.15)
    b = boom(f0=80, f1=40, tp=0.05, ta=0.45, dur=1.5, noise=0.4, seed=91); M.add('drums', DROP, b, gain=0.55)
    kicks = []
    for j in range(nbars):
        bs = DROP + j * BAR; chord = PROG[j % 4]; lj = j % 8         # lj: position inside the 16 s loop
        for k in range(4):                                          # four on the floor + offbeat hats + claps
            st = bs + k * BEAT
            if st >= Ltot: continue
            kicks.append(st); M.add('drums', st, kick(), gain=0.85)
            M.add('drums', st + 0.25, hat(seed=100 + lj * 4 + k), gain=0.16, pan=0.15)
            M.add('drums', st + 0.125, hat(seed=140 + lj * 4 + k, dur=0.05), gain=0.05, pan=-0.2)
            M.add('drums', st + 0.375, hat(seed=180 + lj * 4 + k, dur=0.05), gain=0.06, pan=-0.2)
            if k in (1, 3):
                c = clap(seed=200 + lj * 2 + k); M.add('drums', st, c, gain=0.34); M.add('send', st, c, gain=0.18)
            nb = int(0.21 * SR); xb = np.arange(nb) / SR; f = mtof(ROOT[chord])  # offbeat bass
            bass = tvf(saw(f, nb, 0.0) + 0.6 * saw(f * 1.004, nb, 0.5), 350 + 900 * np.exp(-xb / 0.05), q=1.2, block=32)
            bass = (bass + 0.45 * np.sin(2 * np.pi * f / 2 * xb)) * np.minimum(1, xb / 0.004) * np.clip((0.21 - xb) / 0.03, 0, 1)
            M.add('bass', st + 0.25, bass, gain=0.30)
        nn = int((BAR + 0.15) * SR); xx = np.arange(nn) / SR; PL = np.zeros(nn); PR = np.zeros(nn)
        for i, m in enumerate(CH[chord]):                           # supersaw pad, pumping
            l, r = supersaw(mtof(m), nn, voices=5, spread=0.009, seed=300 + lj * 3 + i); PL += l; PR += r
        e = np.minimum(1, xx / 0.02) * np.clip((BAR + 0.15 - xx) / 0.15, 0, 1)
        M.add('pad', bs, tvf(PL, 3200, 0.7) * e, tvf(PR, 3200, 0.7) * e, gain=0.17); M.add('send', bs, PL * e, PR * e, gain=0.03)
        for s in range(16):                                         # arp keeps running, softer
            st = bs + s * 0.125
            p = pluck(mtof(ARP[chord][STEPS[s % 8]] + 12 * (s % 8 == 3)), 0.13, cut=3000, tau=0.08, seed=400 + lj * 16 + s)
            M.add('mus', st, p, gain=0.11, pan=(0.35 if s % 2 else -0.35)); M.add('send', st, p, gain=0.05)
    g = ducker(n, kicks, depth=0.6, tau=0.14)
    for name in ('pad', 'bass'):
        B = M.get(name); B[0] *= g; B[1] *= g
    S = M.get('send'); wl, wr = reverb(S[0], S[1], ir(rt60=1.5, lo=250, hi=7000), wet=0.45)
    mus = [M.get('mus')[i] + M.get('pad')[i] + M.get('bass')[i] + M.get('drums')[i] + [wl, wr][i] for i in (0, 1)]
    L = mus[0] + M.get('fx')[0]; R = mus[1] + M.get('fx')[1]
    if ending:
        gg = fade_out(n, Ltot, 0.7); L *= gg; R *= gg
        el, er = exit_sound(); L[n - len(el):] += el; R[n - len(er):] += er
    return L, R
