/** Fills a test gallery with finished models from out/trial, plus awkward names and plain pictures. */
import { copyFileSync, mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { project } from './driver.mjs';

const out = join(project, 'out');
const NOW = Date.now();
const MODELS = [
  ['lantern', 'An old brass ship lantern with a green glass window', 'lantern_picture.png', 'lantern_object.png', [7.71, 8.87, 9.22, 12.39], [338, 15], 0, 119],
  ['teapot', 'Teapot', 'teapot_object.png', 'teapot_object.png', [9.19, 7.89, 8.3, 8.59], [355, 15], 1, 90],
  ['dragon', 'A small friendly green dragon standing upright with orange', 'dragon_picture.png', 'dragon_object.png', [10.58, 15.81, 13.12, 11.56], [330, 3], 0, 198],
  ['final_chair', 'Donaudampfschifffahrtselektrizitätenhauptbetriebswerkstuhl', 'inputs/7baa867b.png', 'inputs/7baa867b.png', [7.47, 6.45, 6.52, 5.17], [40, 15], 3, 345],
];
const PICTURES = [['W', 'messy_picture.png'], ['Ein rotes Kästchen <b>"mit" Rand</b>', 'umlaut_picture.png']];

export function fillGallery(home) {
  const add = (number, item, files) => {
    const id = `${NOW - number * 5_400_000}-${number}`;
    const folder = join(home, 'library', id);
    mkdirSync(folder, { recursive: true });
    files.forEach(([from, to]) => copyFileSync(join(out, from), join(folder, to)));
    writeFileSync(join(folder, 'item.json'), JSON.stringify({ id, created: NOW - number * 5_400_000, prompt: null, exact: false, seed: 7, model: null, ...item }));
    return id;
  };
  const ids = {};
  MODELS.forEach(([key, name, picture, object, off, view, closest, uv_pieces], n) => {
    const versions = off.map((value, i) => ({ glb: `${i}.glb`, preview: `${i}.png`, seed: 7 + i, off: value }));
    const model = { recipe: { quality: 'fast', versions: 4, triangles: 50000, texture: 2048 }, versions, chosen: closest, closest, triangles: 50000, uv_pieces, view, seconds: 170 };
    const files = [0, 1, 2, 3].flatMap((i) => ['glb', 'png'].map((end) => [`trial/${key}_${i}.${end}`, `${i}.${end}`]));
    ids[key] = add(n, { name, prompt: name, model }, [[picture, 'picture.png'], [object, 'object.png'], ...files]);
  });
  PICTURES.forEach(([name, file], n) => (ids[`picture${n}`] = add(n + MODELS.length, { name }, [[file, 'picture.png']])));
  return ids;
}
