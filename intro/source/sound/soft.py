"""Sound 3: 'Soft' - the subtle version (noise-based effects, low hit, dark drone)."""
import numpy as np
from synth import SR
import sound_intro as S

def render(Ltot, ending=False):
    n = int(round(Ltot * SR)); fL, fR = S.fx_build(); L = np.zeros(n); R = np.zeros(n)
    k = min(n, len(fL)); L[:k] += fL[:k]; R[:k] += fR[:k]
    bL, bR = S.bed(0.0, n); m = S.master(L + bL, R + bR).astype(float)
    return m[:, 0], m[:, 1]

def exit_sound():
    l, r = S.exit_whoosh(); m = S.master(l, r).astype(float); return m[:, 0], m[:, 1]
