// CodeOps HQ motion template — render scenes from engine.html to MP4.
//
//   node render.js <out_dir> [scene prefixes, comma-separated | all] [--4k] [--png-still]
//
// Examples:
//   node render.js out all            -> every scene, 1920x1080
//   node render.js out 05_,15_ --4k   -> two scenes, 3840x2160
//   node render.js out BG_clean --4k  -> the seamless 16 s background loop
//   node render.js stills all --png-still -> one PNG per scene (end state) instead of video
//
// Needs: Node 18+, `npm install` (Playwright), `npx playwright install chromium`, and ffmpeg on PATH.
const { chromium } = require('playwright');
const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');

const args = process.argv.slice(2);
const outDir = args[0] || 'out';
const filter = args[1] && !args[1].startsWith('--') && args[1] !== 'all' ? args[1].split(',') : null;
const SCALE = args.includes('--4k') ? 2 : 1;
const STILL = args.includes('--png-still');
const FPS = 30;

(async () => {
  fs.mkdirSync(outDir, { recursive: true });
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1920, height: 1080 }, deviceScaleFactor: SCALE });
  page.on('pageerror', e => console.error('PAGE ERROR:', e.message));
  await page.goto('file://' + path.resolve(__dirname, 'engine.html'));
  await page.evaluate(() => document.fonts.ready);
  const names = await page.evaluate(() => window.SCENES);
  for (const n of names) {
    if (filter && !filter.some(p => n.startsWith(p))) continue;
    const dur = await page.evaluate(n => loadScene(n), n);
    await page.evaluate(() => document.fonts.ready);
    if (STILL) {
      await page.evaluate(t => render(t), Math.max(0, dur - 0.05));
      await page.screenshot({ path: path.join(outDir, `${n}.png`) });
      console.log('still', n);
      continue;
    }
    const final = path.join(outDir, `${n}.mp4`), tmp = path.join(outDir, `${n}.part.mp4`);
    if (fs.existsSync(final)) { console.log('skip (exists)', n); continue; }
    const frames = Math.round(dur * FPS);
    const ff = spawn('ffmpeg', ['-loglevel', 'error', '-y', '-f', 'image2pipe', '-c:v', 'mjpeg', '-framerate', String(FPS), '-i', '-',
      '-c:v', 'libx264', '-preset', 'veryfast', '-crf', SCALE === 2 ? '17' : '18', '-pix_fmt', 'yuv420p', '-r', String(FPS),
      '-movflags', '+faststart', tmp]);
    ff.stderr.on('data', d => process.stderr.write(d));
    const t0 = Date.now();
    for (let i = 0; i < frames; i++) {
      await page.evaluate(t => render(t), i / FPS);
      const buf = await page.screenshot({ type: 'jpeg', quality: 92 });
      if (!ff.stdin.write(buf)) await new Promise(r => ff.stdin.once('drain', r));
    }
    ff.stdin.end();
    const code = await new Promise(r => ff.on('close', r));
    if (code === 0) { fs.renameSync(tmp, final); console.log(`${n}: ${frames} frames in ${((Date.now() - t0) / 1000).toFixed(0)} s`); }
    else console.error('ffmpeg failed for', n);
  }
  await browser.close();
})();
