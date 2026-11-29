"""The six intro sounds, built as loopable pieces for motion (`motion intro`) and make-intro.sh.

python3 sounds.py pieces OUTDIR [name ...]     -> OUTDIR/<name>/{intro_A.flac, bed_loop_16s.flac, exit.flac, sound.conf}

The pieces are 24-bit FLAC (lossless). OUTDIR is normally ../../../template/assets/intro: motion embeds
them when it is built, and make-intro.sh reads them from there.

Each sound = intro part (all one-shot sounds and their tails) + a bed that repeats exactly every 16 s + an exit sound.
After the tagline (6.3 s) the music is lowered to a voiceover-friendly level (HOLD_DB)."""
import sys, os, subprocess, importlib, tempfile
import numpy as np, soundfile as sf
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from synth import SR
from master import lufs

TARGET = -15.0                         # loudness of the first 7.5 s, same for every sound so swapping doesn't jump
SOUNDS = {                             # module, intro-part length, end fade, music level under the hold (dB)
    'original':   dict(mod='original',   a_len=8.2,   fade=0.7, hold_db=0.0),
    'bright':     dict(mod='bright',     a_len=8.2,   fade=0.6, hold_db=-10.0),
    'soft':       dict(mod='soft',       a_len=8.2,   fade=0.7, hold_db=-5.0),
    'cinematic':  dict(mod='cinematic',  a_len=13.0,  fade=0.7, hold_db=-5.0),
    'electronic': dict(mod='electronic', a_len=10.25, fade=0.7, hold_db=-11.5),
    'lofi':       dict(mod='lofi',       a_len=8.2,   fade=0.8, hold_db=-11.5),
}

def duck(n, db):
    t = np.arange(n) / SR; p = np.clip((t - 6.3) / 1.0, 0, 1); p = p * p * (3 - 2 * p)
    return 1 - (1 - 10 ** (db / 20)) * p

def raw(name, Ltot):
    c = SOUNDS[name]; m = importlib.import_module(c['mod'])
    L, R = m.render(Ltot, ending=False); g = duck(len(L), c['hold_db'])
    return np.stack([L * g, R * g], 1), np.stack(m.exit_sound(), 1)

def write_f(path, x): sf.write(path, x.astype(np.float32), SR, subtype='FLOAT')

def master(x, gain_db, out, subtype='PCM_24'):
    tmp = tempfile.mktemp(suffix='.wav'); write_f(tmp, x)
    tmp2 = tempfile.mktemp(suffix='.wav')
    subprocess.run(['ffmpeg', '-loglevel', 'error', '-y', '-i', tmp, '-af',
                    f'highpass=f=28:poles=2,volume={gain_db:.3f}dB,aresample=192000,alimiter=limit=0.79:attack=2:release=90:level=false,aresample=48000',
                    '-c:a', 'pcm_f32le', tmp2], check=True)
    y, _ = sf.read(tmp2); os.remove(tmp); os.remove(tmp2)
    if out: sf.write(out, y, SR, subtype=subtype)
    return y

def calibrate(name):
    c = SOUNDS[name]; x, e = raw(name, 7.5); n = len(x); t = np.arange(n) / SR
    x = x * np.sin(np.pi / 2 * np.clip((7.5 - t) / c['fade'], 0, 1))[:, None]; x[n - len(e):] += e
    tmp = tempfile.mktemp(suffix='.wav'); write_f(tmp, x); I, _ = lufs(tmp)
    g0 = g = TARGET - I
    for _ in range(3):                      # the limiter eats some loudness: re-measure after mastering (max +2.5 dB extra)
        y = master(x, g, None); write_f(tmp, y); I, _ = lufs(tmp)
        g = min(g + (TARGET - I), g0 + 2.5)
    os.remove(tmp)
    return g

def pieces(name, outdir):
    c = SOUNDS[name]; d = os.path.join(outdir, name); os.makedirs(d, exist_ok=True)
    g = calibrate(name)
    A = c['a_len']; x, e = raw(name, A + 33.0)
    y = master(x, g, None)
    iA, P = int(round(A * SR)), int(16 * SR)
    sf.write(os.path.join(d, 'intro_A.flac'), y[:iA], SR, subtype='PCM_24', format='FLAC')
    loop = y[iA + P:iA + 2 * P]; sf.write(os.path.join(d, 'bed_loop_16s.flac'), loop, SR, subtype='PCM_24', format='FLAC')
    ex = master(np.concatenate([np.zeros((int(0.2 * SR), 2)), e]), g, None)[int(0.2 * SR):]   # pre-roll so the filter settles
    sf.write(os.path.join(d, 'exit.flac'), ex, SR, subtype='PCM_24', format='FLAC')
    with open(os.path.join(d, 'sound.conf'), 'w') as f:
        f.write(f'A_LEN={A}\nFADE={c["fade"]}\nEXIT_LEN={len(e) / SR:.4f}\n')
    # checks: the loop really repeats, and the intro part runs straight into it
    seam_period = np.abs(y[iA:iA + P] - loop).max()
    jump = np.abs(loop[0] - y[iA - 1]).max(); typ = np.percentile(np.abs(np.diff(loop[:, 0])), 99.9)
    tmp = os.path.join(d, '_loop_check.wav'); sf.write(tmp, np.tile(loop, (2, 1)), SR); Ih, _ = lufs(tmp); os.remove(tmp)
    print(f'{name:10s} gain {g:+5.1f} dB | loop vs previous period max diff {seam_period:.1e} | join step {jump:.1e} (typical {typ:.1e}) | hold bed {Ih} LUFS')

if __name__ == '__main__':
    if sys.argv[1] == 'pieces':
        for nm in (sys.argv[3:] or SOUNDS): pieces(nm, sys.argv[2])
