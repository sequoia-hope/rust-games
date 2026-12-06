// Pictures of the web build (dist/web/) in headless Chrome on the real GPU,
// served by the kit's harness from the working tree by request interception:
// no server and no port, so it works from a worktree too. For example:
//   node tools/shot.mjs --query "spawn=ramp&camera=ride&drive=0.5,0" --name ramp-ride --wait 4
// Options: --query, --name (shots/<name>.png), --wait <s> after ready,
// --backend webgl2.
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { launch, openGame, sleep } from '../../../crates/engine/js/harness.mjs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const args = process.argv.slice(2);
const opt = (k, d) => { const i = args.indexOf(k); return i >= 0 ? args[i + 1] : d; };
const q = new URLSearchParams(opt('--query', ''));
if (opt('--backend', 'webgpu') === 'webgl2') q.set('backend', 'webgl2');
const name = opt('--name', 'shot') + '.png';
const out = path.join(root, 'shots');

const browser = await launch({ root });
try {
  const game = await openGame(browser, {
    root, global: '__rover', page: 'dist/web/index.html', query: q.toString(), downloads: out,
  });
  await sleep(1000 * Number(opt('--wait', 4)));
  console.log(await game.shot(name, out));
  console.log('obs', await game.evalG((G) => G.obs));
  for (const e of game.errors) console.log('[error]', e);
} finally {
  await browser.close();
}
