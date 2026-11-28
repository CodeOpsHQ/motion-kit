"""Render a style, master it (gain to target + limiter) and report loudness by section.
python3 master.py <style> <length> <out.wav> [--target -15]"""
import sys, subprocess, re, importlib, os, tempfile
import numpy as np, soundfile as sf
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from synth import SR

def lufs(path, start=None, dur=None):
    args = ['ffmpeg', '-nostats', '-hide_banner']
    if start is not None: args += ['-ss', str(start)]
    if dur is not None: args += ['-t', str(dur)]
    o = subprocess.run(args + ['-i', path, '-af', 'ebur128=peak=true:framelog=quiet', '-f', 'null', '-'], capture_output=True, text=True).stderr
    I = float(re.search(r'I:\s+(-?[\d.]+) LUFS', o).group(1)); tp = float(re.search(r'True peak:\s+Peak:\s+(-?[\d.inf]+)', o, re.S).group(1))
    return I, tp

def momentary(path):
    f = tempfile.mktemp(suffix='.txt')
    subprocess.run(['ffmpeg', '-nostats', '-hide_banner', '-i', path, '-af',
                    f'ebur128=metadata=1,ametadata=print:key=lavfi.r128.M:file={f}', '-f', 'null', '-'], capture_output=True)
    T, V = [], []
    for line in open(f):
        m = re.search(r'pts_time:([\d.]+)', line)
        if m: T.append(float(m.group(1)))
        m = re.search(r'lavfi.r128.M=(-?[\d.inf]+)', line)
        if m: V.append(float(m.group(1)))
    return np.array(T[:len(V)]), np.array(V)

def main():
    style, Ltot, out = sys.argv[1], float(sys.argv[2]), sys.argv[3]
    target = float(sys.argv[sys.argv.index('--target') + 1]) if '--target' in sys.argv else -15.0
    mod = importlib.import_module(style)
    L, R = mod.render(Ltot)
    raw = out.replace('.wav', '_raw.wav')
    pk = max(np.abs(L).max(), np.abs(R).max())
    sf.write(raw, (np.stack([L, R], 1) / pk * 0.5).astype(np.float32), SR, subtype='FLOAT')
    I, _ = lufs(raw, 0, 7.5)
    g = target - I
    subprocess.run(['ffmpeg', '-loglevel', 'error', '-y', '-i', raw, '-af',
                    f'highpass=f=28:poles=2,volume={g:.2f}dB,alimiter=limit=0.79:attack=2:release=90:level=false,aformat=sample_rates=48000',
                    '-c:a', 'pcm_s24le', out], check=True)
    I7, tp = lufs(out, 0, 7.5); Iall, tpall = lufs(out)
    print(f'{style} {Ltot}s: gain {g:+.1f} dB | first 7.5 s I {I7} LUFS | whole I {Iall} LUFS | TP {tpall} dBTP')
    T, M = momentary(out)
    for a, b, name in [(0, 1.8, 'dot/ring/bar'), (1.8, 2.55, 'typing'), (2.5, 3.0, 'click'), (3.0, 4.25, 'build to reveal'),
                       (4.25, 5.3, 'REVEAL'), (5.3, 6.3, 'tagline'), (6.5, Ltot - 1, 'hold (under VO)')]:
        m = (T > a + 0.4) & (T <= b)
        if m.any(): print(f'   {name:18s} momentary max {M[m].max():6.1f}  median {np.median(M[m]):6.1f} LUFS')

if __name__ == '__main__':
    main()
