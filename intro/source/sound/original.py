"""Sound 1: the audio from the user's original intro (intro_Black.mp4), re-timed to this animation.
It is 120 BPM music + effects, so instead of stretching it we cut out exactly one beat between the typing and the
click: the typing lands on the typing and the big hit lands on the logo reveal (orig 5.20 s -> 4.25 s)."""
import os
import numpy as np, soundfile as sf
from synth import SR, nz
import sound_intro as S

SRC = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'original_intro_audio.wav')
START = 0.45            # orig time that plays at 0.00 s  -> typing 2.31 s lands at 1.86 s
CUT = (2.98, 3.48)      # one beat removed (0.5 s @ 120 BPM)  -> click 3.57 -> 2.62, hit 5.20 -> 4.25

def spliced():
    x, sr = sf.read(SRC); assert sr == SR, sr
    xf = int(0.03 * SR)
    a = x[int(START * SR):int(CUT[0] * SR) + xf]; b = x[int(CUT[1] * SR):]
    w = np.linspace(0, np.pi / 2, xf)[:, None]
    mid = a[-xf:] * np.cos(w) + b[:xf] * np.sin(w)
    y = np.concatenate([a[:-xf], mid, b[xf:]])
    k = int(0.06 * SR); y[:k] *= np.linspace(0, 1, k)[:, None]
    return y

def render(Ltot, ending=False):
    n = int(round(Ltot * SR)); y = spliced(); out = np.zeros((n, 2)); k = min(n, len(y)); out[:k] = y[:k]
    t = np.arange(n) / SR; idx = np.round(t * SR).astype(np.int64) % int(16 * SR)
    room = np.clip((t - 5.6) / 1.2, 0, 1) * 0.006                       # quiet air under the hold, no notes
    out[:, 0] += room * S.pn('rl', 11, 60, 380, 0.3)[idx]; out[:, 1] += room * S.pn('rr', 12, 60, 380, 0.3)[idx]
    return out[:, 0], out[:, 1]

def exit_sound():
    z = np.zeros(int(0.05 * SR)); return z, z.copy()
