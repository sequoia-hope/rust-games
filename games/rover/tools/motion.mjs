// How evenly the web build (dist/web/) moves what it draws: Rover, the
// camera's eye and the way it looks, frame by frame in headless Chrome on
// the real GPU (the kit's js/motion.mjs, which says what the numbers mean;
// no server needed, so it works from a worktree too). For example:
//   node tools/motion.mjs --query "spawn=road&drive=0.8,0" --name road --limit 0.2
//   node tools/motion.mjs --query "spawn=yard&pan=1" --name yard-pan --limit 0.2
//   node tools/motion.mjs --query "spawn=yard" --drag 6 --name yard-drag --limit 0
// Options: --query, --name (shots/motion-<name>.json), --secs <s> recorded
// (10), --wait <s> first (3), --drag <px>, --backend webgl2, --limit <share>.
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { run } from '../../../crates/engine/js/motion.mjs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const { ok } = await run({ root, defaults: { global: '__rover', page: 'dist/web/index.html' } });
process.exit(ok ? 0 : 1);
