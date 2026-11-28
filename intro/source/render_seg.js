// Render one time-range of the intro to 4K H.264 (or PNG frames with --alpha).
// node render_seg.js <out.mp4|dir> --t0 <sec> --frames <n> [--exit-at <sec|inf>] [--alpha] [--html intro.html]
const { chromium } = require('playwright');
const { spawn } = require('child_process');
const fs = require('fs'); const path = require('path');
const a = process.argv.slice(2); const out = a[0];
const opt = (k, d) => { const i = a.indexOf(k); return i >= 0 ? a[i + 1] : d; };
const ALPHA = a.includes('--alpha');
const T0 = parseFloat(opt('--t0', '0')), N = parseInt(opt('--frames', '225'), 10);
const EXIT = opt('--exit-at', 'inf'); const HTML = opt('--html', 'intro.html');
const SCALE = 2, FPS = 30;
(async () => {
  if (!ALPHA && fs.existsSync(out)) { console.log('exists, skipping', out); return; }
  const b = await chromium.launch();
  const p = await b.newPage({ viewport: { width: 1920, height: 1080 }, deviceScaleFactor: SCALE });
  p.on('pageerror', e => console.error('ERR', e.message));
  await p.addInitScript(x => { window.EXIT_AT = x === 'inf' ? 1e6 : parseFloat(x); }, EXIT);
  await p.goto('file://' + path.resolve(__dirname, HTML));
  await p.evaluate(() => document.fonts.ready); await p.waitForTimeout(800);
  if (ALPHA) { await p.evaluate(() => setAlpha(true)); fs.mkdirSync(out, { recursive: true }); }
  let ff;
  if (!ALPHA) {
    ff = spawn('ffmpeg', ['-loglevel', 'error', '-y', '-f', 'image2pipe', '-c:v', 'mjpeg', '-framerate', String(FPS), '-i', '-',
      '-c:v', 'libx264', '-preset', 'slow', '-crf', '14', '-pix_fmt', 'yuv420p', '-r', String(FPS),
      '-video_track_timescale', '15360', '-movflags', '+faststart', out + '.part.mp4']);
    ff.stderr.on('data', d => process.stderr.write(d));
  }
  const t0 = Date.now();
  for (let i = 0; i < N; i++) {
    await p.evaluate(t => render(t), T0 + i / FPS);
    if (ALPHA) await p.screenshot({ path: path.join(out, `f_${String(i).padStart(4, '0')}.png`), omitBackground: true });
    else { const buf = await p.screenshot({ type: 'jpeg', quality: 95 }); if (!ff.stdin.write(buf)) await new Promise(r => ff.stdin.once('drain', r)); }
    if (i % 60 === 0) console.log(out, i, '/', N);
  }
  if (!ALPHA) { ff.stdin.end(); const code = await new Promise(r => ff.on('close', r)); if (code === 0) fs.renameSync(out + '.part.mp4', out); }
  console.log('done', out, N, 'frames in', ((Date.now() - t0) / 1000).toFixed(0), 's');
  await b.close();
})();
