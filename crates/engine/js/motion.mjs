// How evenly a web build moves what it draws. Opens the build in headless
// Chrome on the real GPU (the harness: no server), records every frame's
// time from requestAnimationFrame beside what the client says it drew that
// frame, and reports how far each frame's motion was from steady motion.
// A loop that blends between the wrong simulation states, a camera that
// snaps, a game clock that disagrees with the display's: none of these
// makes a frame late, so no frame-time graph shows them, and a still
// picture cannot. Each shows here, as frames that moved too little or too
// much (the kit's DECISIONS D16 and D17).
//
// The client's side: each frame it sets the status global's `drawn` to a
// JSON string
//   {"f": <frame number>, "dt": <the frame time the game used, s>,
//    "clock": [<frames timed by the display>, <frames not>],   (optional)
//    "<name>": [x, y, z, ...], ...     any number of drawn points, m
//    "look": [x, y, z]}                the camera's forward, a unit vector (optional)
// with whatever it draws as it draws it (the interpolated pose, the
// camera's eye), not the simulation's latest state.
//
//   node tools/motion.mjs --query "spawn=road&drive=0.8,0" --name road
//       [--secs 10] [--wait 3] [--backend webgl2] [--device desktop]
//       [--drag 6]      a real mouse drag across the canvas, that many px a move
//       [--limit 0.2]   exit 1 if a frame's motion is further than that share from steady
//       [--page dist/web/index.html] [--global __game] [--out shots]
//
// Every measure is a share of steady motion: 0 is even, 1 is a frame that
// stood still or moved double. `by_game` divides each frame's motion by
// the frame time the game used (the frame loop's own doing); `by_display`
// by the display's interval (what is seen). Steady motion is the rate over
// the half second around the frame, so speeding up and turning are not
// unevenness; frames in which the thing hardly moves are left out.
// With `--drag` the moves do not come one a frame, so evenness means
// nothing: what is checked is that every move turns the view by the same
// angle (`drag_turns.odd` counts the frames that turned by something else).

import fs from 'node:fs';
import path from 'node:path';
import { launch, openGame, sleep } from './harness.mjs';
import { argv, isMain, projectRoot, statusGlobal } from './server.mjs';

const sub = (a, b) => a.map((v, i) => v - b[i]);
const len = (a) => Math.hypot(...a);
const sorted = (xs) => [...xs].sort((a, b) => a - b);
const at = (s, p) => s[Math.min(s.length - 1, Math.floor(p * s.length))];
const mean = (xs) => xs.reduce((a, b) => a + b, 0) / Math.max(1, xs.length);
const round = (x, n = 2) => (Number.isFinite(x) ? Number(x.toFixed(n)) : null);

/// How far each frame's motion (`moved[i]` in `dt[i]` seconds) is from the
/// rate around it, as a share; `least` is the rate under which a frame is
/// left out. Null when nothing moved.
export function evenness(moved, dt, least) {
  const off = [];
  for (let i = 0; i < moved.length; i++) {
    let m = 0, t = 0;
    for (let j = i, s = 0; j >= 0 && s < 0.25; j--) { m += moved[j]; t += dt[j]; s += dt[j]; }
    for (let j = i + 1, s = 0; j < moved.length && s < 0.25; j++) { m += moved[j]; t += dt[j]; s += dt[j]; }
    const rate = m / t;
    if (!(rate >= least)) continue;
    off.push(Math.abs(moved[i] / (rate * dt[i]) - 1));
  }
  if (!off.length) return null;
  const s = sorted(off);
  return {
    frames: off.length,
    mean: round(mean(off), 3),
    p95: round(at(s, 0.95), 3),
    worst: round(s[s.length - 1], 3),
    off20: round(off.filter((x) => x > 0.2).length / off.length, 3),
    off50: round(off.filter((x) => x > 0.5).length / off.length, 3),
  };
}

/// Records `secs` seconds of an open game (a harness `Game`): one row a
/// drawn frame, the display's time (`now`, ms) beside the client's `drawn`.
/// `drag`: hold the mouse down on `canvas` and move it that many pixels at
/// a time meanwhile.
export async function record(game, { secs = 10, drag = 0, canvas = '#game' } = {}) {
  await game.page.evaluate((g) => {
    const rec = (window.__motion = { rows: [], on: true });
    const frame = (now) => {
      if (!rec.on) return;
      requestAnimationFrame(frame);
      rec.rows.push([now, window[g].drawn]);
    };
    requestAnimationFrame(frame);
  }, game.global);
  if (drag) {
    const box = await game.page.evaluate((sel) => {
      const b = document.querySelector(sel).getBoundingClientRect();
      return { x: b.x, y: b.y, w: b.width, h: b.height };
    }, canvas);
    let x = box.x + box.w * 0.3;
    const y = box.y + box.h * 0.5;
    await game.page.mouse.move(x, y);
    await game.page.mouse.down();
    const end = Date.now() + secs * 1000;
    while (Date.now() < end) {
      x += drag;
      await game.page.mouse.move(x, y);
      await game.page.evaluate(() => new Promise((ok) => requestAnimationFrame(ok)));
    }
    await game.page.mouse.up();
  } else {
    await sleep(1000 * secs);
  }
  const rows = await game.page.evaluate(() => { window.__motion.on = false; return window.__motion.rows; });
  const frames = [];
  let last = null;
  for (const [now, text] of rows) {
    if (!text) continue;
    const d = JSON.parse(text);
    if (last && d.f === last.f) { last.missed += 1; continue; }
    last = { now, missed: 0, ...d };
    frames.push(last);
  }
  return frames;
}

/// The report of a recording.
export function report(frames, { drag = 0 } = {}) {
  if (frames.length < 10) return { frames: frames.length, error: 'the client published no `drawn` (or hardly any frames)' };
  const rest = frames.slice(2);
  // The page's callback runs before or after the game's in a frame: take
  // the pairing in which the two clocks agree best.
  const raf = (shift) => rest.map((f, i) => (frames[i + 2 - shift].now - frames[i + 1 - shift].now) / 1000);
  const game_dt = rest.map((f) => f.dt);
  const gap = (shift) => Math.sqrt(mean(raf(shift).map((v, i) => (v - game_dt[i]) ** 2)));
  const shift = gap(0) <= gap(1) ? 0 : 1;
  const display = raf(shift);
  const ms = sorted(display.map((v) => v * 1000));
  const median = at(ms, 0.5);
  const both = (moved, least) => ({ by_game: evenness(moved, game_dt, least), by_display: evenness(moved, display, least) });
  const out = {
    frames: frames.length,
    // Display frames in which the client drew nothing new.
    missed: frames.reduce((a, f) => a + f.missed, 0),
    frame_ms: { median: round(median), p95: round(at(ms, 0.95)), worst: round(ms[ms.length - 1]), late: ms.filter((v) => v > 1.5 * median).length },
    // How far the frame time the game used is from the display's, ms.
    clock_ms: { rms: round(gap(shift) * 1000), worst: round(Math.max(...display.map((v, i) => Math.abs(v - game_dt[i]))) * 1000) },
    // Frames timed by the display's clock, and not (pk_shell's `clock`).
    clock: frames[frames.length - 1].clock ?? null,
    points: {},
  };
  const points = Object.keys(frames[0]).filter((k) => !['look', 'clock'].includes(k) && Array.isArray(frames[0][k]) && frames[0][k].length >= 3);
  for (const key of points) {
    const moved = rest.map((f, i) => len(sub(f[key].slice(0, 3), frames[i + 1][key].slice(0, 3))));
    out.points[key] = {
      ...both(moved, 0.2),
      // The largest move in one frame beyond the usual around it, m.
      jump_m: round(Math.max(0, ...moved.map((m, i) => m - at(sorted(moved.slice(Math.max(0, i - 15), i + 16)), 0.5))), 3),
    };
  }
  if (frames[0].look) {
    const turned = rest.map((f, i) => {
      const a = f.look, b = frames[i + 1].look;
      return Math.acos(Math.max(-1, Math.min(1, a[0] * b[0] + a[1] * b[1] + a[2] * b[2])));
    });
    out.turn = both(turned, 0.1);
    if (drag) {
      const moving = turned.filter((v) => v > 1e-5);
      const one = at(sorted(moving), 0.5);
      out.drag_turns = {
        moves: moving.length,
        one_deg: round((one * 180) / Math.PI, 3),
        odd: moving.filter((v) => Math.abs(v / one - Math.round(v / one)) > 0.05).length,
      };
    }
  }
  return out;
}

/// The worst frame of a report, by the display's clock (a drag: the
/// frames that turned by something other than whole moves).
export function worst(rep, { drag = 0 } = {}) {
  if (drag) return rep.drag_turns?.odd ?? 0;
  const all = [...Object.values(rep.points ?? {}), rep.turn ?? {}];
  return Math.max(0, ...all.map((p) => p.by_display?.worst ?? 0));
}

export async function run({ args = process.argv.slice(2), defaults = {}, root = projectRoot() } = {}) {
  const { opt } = argv(args);
  const query = new URLSearchParams(defaults.query || '');
  for (const [k, v] of new URLSearchParams(opt('--query', ''))) query.set(k, v);
  const backend = opt('--backend', defaults.backend || 'webgpu');
  if (backend === 'webgl2') query.set('backend', 'webgl2');
  const name = opt('--name', 'run');
  const secs = Number(opt('--secs', 10));
  const drag = Number(opt('--drag', 0));
  const limit = opt('--limit', null);
  const out = path.resolve(root, opt('--out', defaults.out || 'shots'));
  const browser = await launch({ root });
  try {
    const game = await openGame(browser, {
      root,
      global: opt('--global', null) || defaults.global || statusGlobal(opt),
      page: opt('--page', defaults.page || 'dist/next/index.html'),
      device: opt('--device', 'desktop'),
      query: query.toString(),
    });
    await sleep(1000 * Number(opt('--wait', 3)));
    const frames = await record(game, { secs, drag, canvas: defaults.canvas || '#game' });
    const rep = { name, query: query.toString(), backend, drag, ...report(frames, { drag }) };
    fs.mkdirSync(out, { recursive: true });
    fs.writeFileSync(path.join(out, `motion-${name}.json`), JSON.stringify({ report: rep, frames }, null, 1));
    console.log(JSON.stringify(rep, null, 1));
    for (const e of game.errors) console.log('[error]', e);
    let ok = !rep.error;
    if (ok && limit !== null) {
      const w = worst(rep, { drag });
      if (!(w <= Number(limit))) {
        console.log(`UNEVEN: the worst frame is ${w}, over the limit ${limit}`);
        ok = false;
      }
    }
    return { report: rep, frames, ok };
  } finally {
    await browser.close();
  }
}

if (isMain(import.meta.url)) {
  const { ok } = await run();
  process.exit(ok ? 0 : 1);
}
