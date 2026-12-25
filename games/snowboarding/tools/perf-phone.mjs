// A cheap Android phone, as near as a desktop can stand in for one: every
// course of the web build ridden by the autopilot in headless Chrome on the
// WebGL2 build (what such a phone gets), behind an Android user agent, a
// phone's viewport and pixel ratio, a touch screen, the cores, memory and
// GPU name of the device preset (what the game's own pick of a quality
// tier reads), and the page's main thread slowed by the preset's factor.
// For each course it prints, and with --json saves:
//
//   first    seconds from the page's start to the game's fourth frame
//            (the download is from disk: this is compile, build and warm-up)
//   fps      frames a second while riding (all of them, over the time)
//   gap      ms between frames while riding, median and 95th percentile
//   cpu      ms of the main thread inside a frame (the wasm and its GL
//            calls), median and 95th percentile
//   draws    WebGL draw calls a frame, the shadow pass included
//   tris     triangles a frame, likewise
//   canvas   the canvas's backing store, and its megapixels
//   heap     the wasm heap in MB at the end
//   quality  the tier the game ended on (it may step down while it rides)
//
// What this can and cannot show. `--gpu hardware` (the default) draws on
// this machine's GPU with the frame rate unlocked: next to a phone's, that
// GPU is free, so `gap` there is the *CPU's* frame (the slowed main thread:
// Bevy's systems, the render world, the GL calls) and says nothing of
// pixels. `--gpu software` draws with SwiftShader, on the CPU and without
// the slow-down: its `fps` falls with the pixels shaded, the samples of
// MSAA and the length of the fragment shader, which is what a phone's
// fill-rate-bound GPU pays too, so it ranks changes to those, but its
// numbers are not a phone's (it has no tiles and no bandwidth limit).
// SwiftShader spreads over every core it is given and on many it is too
// fast to tell anything: give it two (`taskset -c 0,1 node ...`, or
// `reserve -c 2 -- node ...`). Read `fps` there, not `gap`: the page's
// frames come in bursts while the rasteriser catches up. Neither shows a
// Mali's or an Adreno's real fill rate, a tile-based GPU's price for MSAA
// resolved outside the tile, a phone's driver compiling shaders (seconds,
// on some), heat throttling after a few minutes, or a browser killing a
// tab for memory. A real phone still has the last word: `logs/client.jsonl`
// has what each one reported (the tier it was given, its GPU's name, its
// frame times).
//
//   node tools/perf-phone.mjs [--device low|mid|high] [--gpu hardware|software]
//       [--portrait] [--seconds 10] [--courses crystal,pipe] [--query quality=low]
//       [--throttle 5] [--dpr 2.625] [--dist dist/web] [--json out.json] [--label x]
//       [--wait 180] [--runs 3]
//
// `--runs n` rides each course n times and keeps the run with the lowest
// median `cpu`: other work on this machine only ever slows a run, so on a
// busy one the best of a few is the nearest to the truth.
//
// It reads the build from `--dist` on disk (request interception, as the
// kit's harness does): no server and no port, so it works in a worktree.
// With `--url <base>` it rides a served build instead.
import puppeteer from 'puppeteer-core';
import fs from 'node:fs/promises';
import path from 'node:path';

const args = process.argv.slice(2);
const opt = (k, d) => (args.includes(k) ? args[args.indexOf(k) + 1] : d);
const flag = (k) => args.includes(k);
const ROOT = path.resolve(path.dirname(new URL(import.meta.url).pathname), '..');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// The phones stood in for. `throttle` is how many times slower than this
// machine's the phone's big core is taken to be for wasm: a guess (a
// Cortex-A53/A55 is about a sixth of a desktop core, an A76 a third), so
// compare runs at the same preset rather than read a frame rate off one.
const ANDROID = (model) =>
  `Mozilla/5.0 (Linux; Android 13; ${model}) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/151.0.0.0 Mobile Safari/537.36`;
const DEVICES = {
  // A 2020-22 budget phone: eight small cores, 3 GB (the browser says 2),
  // a Mali-G52. The game picks Low for it.
  low: { ua: ANDROID('SM-A135F'), cores: 8, memory: 2, renderer: 'Mali-G52 MC2', vendor: 'ARM', dpr: 2.625, throttle: 6 },
  // A mid-range one: 6 GB (the browser says 4), a Mali-G76. Medium.
  mid: { ua: ANDROID('SM-A515F'), cores: 8, memory: 4, renderer: 'Mali-G76 MC4', vendor: 'ARM', dpr: 2.625, throttle: 4 },
  // A flagship: 8 GB and more, an Adreno 740. High, as an iPhone has it.
  high: { ua: ANDROID('SM-S911B'), cores: 8, memory: 8, renderer: 'Adreno (TM) 740', vendor: 'Qualcomm', dpr: 3, throttle: 2 },
};

const device = DEVICES[opt('--device', 'low')];
if (!device) throw new Error(`--device: one of ${Object.keys(DEVICES).join(', ')}`);
const gpu = opt('--gpu', 'hardware');
if (!['hardware', 'software'].includes(gpu)) throw new Error('--gpu: hardware or software');
const dpr = Number(opt('--dpr', device.dpr));
const throttle = Number(opt('--throttle', gpu === 'software' ? 1 : device.throttle));
const seconds = Number(opt('--seconds', 10));
const wait = 1000 * Number(opt('--wait', 180));
const runs = Number(opt('--runs', 1));
const courses = opt('--courses', 'crystal,timber,avalanche,pipe').split(',');
const [vw, vh] = flag('--portrait') ? [412, 915] : [915, 412];
const dist = path.resolve(ROOT, opt('--dist', 'dist/web'));
const served = opt('--url', null);
const ORIGIN = 'https://snowboarding.test';
const base = served ? (served.endsWith('/') ? served : served + '/') : ORIGIN + '/';

const TYPES = {
  '.html': 'text/html', '.js': 'text/javascript', '.json': 'application/json', '.wasm': 'application/wasm',
  '.ttf': 'font/ttf', '.mp3': 'audio/mpeg', '.txt': 'text/plain', '.png': 'image/png',
};

// In the page, before any of its scripts: the phone's cores, memory and
// GPU name; and the counters. A frame is one requestAnimationFrame
// callback (winit draws in it; the page's own polling stops at the fourth
// frame, before the counting starts).
function instrument(device) {
  const def = (o, k, v) => { try { Object.defineProperty(o, k, { get: () => v, configurable: true }); } catch {} };
  def(Navigator.prototype, 'hardwareConcurrency', device.cores);
  def(Navigator.prototype, 'deviceMemory', device.memory);
  const P = (window.__perf = { on: false, cpu: [], gap: [], draws: 0, tris: 0, last: 0 });
  const raf = window.requestAnimationFrame.bind(window);
  window.requestAnimationFrame = (cb) => raf((t) => {
    const t0 = performance.now();
    try { return cb(t); } finally {
      if (P.on) {
        P.cpu.push(performance.now() - t0);
        if (P.last) P.gap.push(t0 - P.last);
      }
      P.last = t0;
    }
  });
  const GL = window.WebGL2RenderingContext?.prototype;
  if (!GL) return;
  // (index of the vertex count, index of the instance count or -1)
  const DRAWS = { drawArrays: [2, -1], drawElements: [1, -1], drawArraysInstanced: [2, 3], drawElementsInstanced: [1, 4], drawRangeElements: [3, -1] };
  for (const [name, [n, inst]] of Object.entries(DRAWS)) {
    const orig = GL[name];
    GL[name] = function (...a) {
      if (P.on) {
        P.draws++;
        const count = a[n] | 0, k = inst < 0 ? 1 : a[inst] | 0;
        P.tris += (a[0] === 4 ? Math.floor(count / 3) : a[0] === 5 || a[0] === 6 ? Math.max(0, count - 2) : 0) * k;
      }
      return orig.apply(this, a);
    };
  }
  const getParameter = GL.getParameter;
  GL.getParameter = function (p) {
    if (p === 0x9246) return device.renderer; // UNMASKED_RENDERER_WEBGL
    if (p === 0x9245) return device.vendor; // UNMASKED_VENDOR_WEBGL
    return getParameter.call(this, p);
  };
}

const flags = ['--ignore-gpu-blocklist', '--mute-audio', '--autoplay-policy=no-user-gesture-required',
  '--disable-blink-features=WebGPU', '--disable-features=WebGPU',
  // The frame rate unlocked: a frame takes as long as it takes.
  '--disable-frame-rate-limit', '--disable-gpu-vsync'];
if (gpu === 'software') flags.push('--use-angle=swiftshader', '--enable-unsafe-swiftshader');
else flags.push('--enable-gpu', '--use-angle=vulkan');

const pct = (a, p) => {
  if (!a.length) return NaN;
  const s = [...a].sort((x, y) => x - y);
  return s[Math.min(s.length - 1, Math.floor((p / 100) * s.length))];
};

const browser = await puppeteer.launch({
  executablePath: process.env.CHROME_PATH || '/usr/bin/google-chrome', headless: 'new', args: flags, protocolTimeout: 600000,
});
const IGNORE = [/favicon/, /AudioContext was not allowed/, /Failed to load resource/];
const rows = [];
const problems = [];
try {
  for (const course of courses) {
    let best = null;
    for (let run = 0; run < runs; run++) {
      const page = await browser.newPage();
      const mine = [];
      page.on('console', (m) => {
        const t = m.text();
        if (m.type() === 'error' && !IGNORE.some((r) => r.test(t))) mine.push(`[console] ${t.slice(0, 400)}`);
        if (/panicked|RuntimeError|unreachable/.test(t)) mine.push(`[panic] ${t.slice(0, 400)}`);
      });
      page.on('pageerror', (e) => mine.push(`[pageerror] ${String(e).slice(0, 400)}`));
      if (!served) {
        await page.setRequestInterception(true);
        page.on('request', async (req) => {
          const url = new URL(req.url());
          if (url.origin !== ORIGIN) return req.continue();
          // The page's reports (tools/serve.py logs them): taken and dropped.
          if (req.method() === 'POST') return req.respond({ status: 204 });
          const rel = decodeURIComponent(url.pathname).replace(/^\/+/, '') || 'index.html';
          const file = path.join(dist, rel);
          if (!file.startsWith(dist)) return req.respond({ status: 403 });
          try {
            const body = await fs.readFile(file);
            await req.respond({ status: 200, contentType: TYPES[path.extname(file)] || 'application/octet-stream', body });
          } catch {
            await req.respond({ status: 404 });
          }
        });
      }
      await page.setUserAgent(device.ua);
      await page.setViewport({ width: vw, height: vh, deviceScaleFactor: dpr, isMobile: true, hasTouch: true, isLandscape: vw > vh });
      await page.evaluateOnNewDocument(instrument, device);
      const cdp = await page.createCDPSession();
      if (throttle > 1) await cdp.send('Emulation.setCPUThrottlingRate', { rate: throttle });
      const q = new URLSearchParams(`course=${course}&go=1&auto=1&backend=webgl2&radio=off`);
      // In software a frame is a quarter of a second: straight past the
      // countdown and the drop-in (`skip`), which would take minutes.
      if (gpu === 'software') q.set('skip', '2');
      for (const [k, v] of new URLSearchParams(opt('--query', ''))) q.set(k, v);
      // Waits for `fn` in the page; a timeout says what the game was doing.
      const until = async (fn, what, timeout) => {
        try {
          await page.waitForFunction(fn, { timeout, polling: 50 });
        } catch (e) {
          const sb = await page.evaluate(() => JSON.stringify(window.__sb)).catch(() => '?');
          throw new Error(`${course}: no ${what} within ${timeout / 1000} s\n  game: ${sb}\n  ${mine.join('\n  ')}`, { cause: e });
        }
      };
      const t0 = Date.now();
      await page.goto(`${base}?${q}`);
      await until(() => (window.__sb?.frames || 0) > 3 || window.__sb?.state === 'failed', 'fourth frame', wait);
      const first = (Date.now() - t0) / 1000;
      // Past the countdown and the drop-in, into the run.
      await until(() => ['running', 'done', 'failed', 'crashed'].includes(window.__sb?.state), 'run', wait);
      await sleep(1500);
      await page.evaluate(() => { const P = window.__perf; P.cpu = []; P.gap = []; P.draws = 0; P.tris = 0; P.last = 0; P.since = performance.now(); P.on = true; });
      await sleep(seconds * 1000);
      const r = await page.evaluate(() => {
        const P = window.__perf; P.on = false;
        const c = document.getElementById('game'), sb = window.__sb;
        return { cpu: P.cpu, gap: P.gap, span: P.last - P.since, draws: P.draws, tris: P.tris, w: c.width, h: c.height, state: sb.state, screen: sb.screen,
          heap: sb.memMB?.() ?? 0, quality: sb.quality ?? '-', ratio: sb.ratio ?? null, error: sb.error };
      });
      const n = r.cpu.length;
      const row = {
        course, first: +first.toFixed(1), frames: n, fps: +((1000 * (n - 1)) / Math.max(1, r.span)).toFixed(1),
        gap50: +pct(r.gap, 50).toFixed(1), gap95: +pct(r.gap, 95).toFixed(1),
        cpu50: +pct(r.cpu, 50).toFixed(1), cpu95: +pct(r.cpu, 95).toFixed(1),
        draws: Math.round(r.draws / Math.max(1, n)), tris: Math.round(r.tris / Math.max(1, n)),
        canvas: `${r.w}x${r.h}`, mp: +((r.w * r.h) / 1e6).toFixed(2), heap: r.heap, quality: r.quality,
      };
      if (!best || row.cpu50 < best.cpu50) best = row;
      console.log(`${course}: first frame ${row.first} s; ${row.fps} fps; gap ${row.gap50}/${row.gap95} ms; cpu ${row.cpu50}/${row.cpu95} ms; ` +
        `${row.draws} draws, ${row.tris} tris; canvas ${row.canvas} (${row.mp} MP); heap ${row.heap} MB; quality ${row.quality}`);
      if (r.state === 'failed' || r.state === 'crashed') mine.push(`[${r.state}] ${r.error}`);
      if (r.screen !== 'ride') mine.push(`[screen] on ${r.screen}, not riding`);
      if (n < seconds) mine.push(`[frozen] ${n} frames in ${seconds} s`);
      problems.push(...[...new Set(mine)].map((p) => `${course}: ${p}`));
      await page.close();
    }
    rows.push(best);
  }
} finally {
  await browser.close();
}

const head = ['course', 'first s', 'fps', 'gap p50', 'gap p95', 'cpu p50', 'cpu p95', 'draws', 'tris', 'canvas', 'MP', 'heap MB', 'quality'];
const body = rows.map((r) => [r.course, r.first, r.fps, r.gap50, r.gap95, r.cpu50, r.cpu95, r.draws, r.tris, r.canvas, r.mp, r.heap, r.quality].map(String));
const wide = head.map((h, i) => Math.max(h.length, ...body.map((b) => b[i].length)));
const line = (cells) => cells.map((c, i) => c.padEnd(wide[i])).join('  ');
console.log(`\n${opt('--label', 'run')}: device ${opt('--device', 'low')} (${device.renderer}, ${device.memory} GB), ` +
  `${vw}x${vh} at ${dpr}x, gpu ${gpu}, main thread ${throttle}x slower, ${seconds} s a course`);
console.log(line(head));
for (const b of body) console.log(line(b));
const json = opt('--json', null);
if (json) {
  await fs.writeFile(json, JSON.stringify({ label: opt('--label', 'run'), device: opt('--device', 'low'), gpu, throttle, dpr,
    viewport: `${vw}x${vh}`, seconds, query: opt('--query', ''), rows }, null, 2) + '\n');
}
if (problems.length) {
  console.log('\nFAILED:');
  for (const p of problems.slice(0, 20)) console.log('  ' + p);
  process.exit(1);
}
