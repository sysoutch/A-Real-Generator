/**
 * Takes the pictures shown in the README: node screenshots.mjs <empty folder> <gallery folder>
 * The gallery folder holds finished items of the app, copied so the originals stay as they are.
 * Every item is opened and shown by its own name.
 */
import { cpSync, mkdirSync, readdirSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { openApp, project } from './driver.mjs';

const [out, gallery] = process.argv.slice(2).map((path) => resolve(path));
const images = join(project, 'docs', 'images');
const MODEL_LOADS = 2500;
const home = join(out, 'home');
mkdirSync(images, { recursive: true });
cpSync(gallery, join(home, 'library'), { recursive: true });
const items = readdirSync(gallery).map((id) => JSON.parse(readFileSync(join(gallery, id, 'item.json'), 'utf8')));
const idOf = (word) => items.find((item) => item.name.toLowerCase().includes(word)).id;

const { page, problems, size, close } = await openApp(home);
const tab = (name) => page.locator('nav button', { hasText: name }).click();
const open = async (word) => {
  await tab('Gallery');
  await page.locator(`[data-id="${idOf(word)}"] .open`).click();
  await page.waitForTimeout(MODEL_LOADS);
};
const look = (name) => page.locator('.tools label', { hasText: name }).click();
const shot = async (name) => {
  await page.mouse.move(0, 0);
  await page.waitForTimeout(600);
  await page.screenshot({ path: join(images, `${name}.png`) });
};

try {
  await size(1360, 860);
  await open('dragon');
  await shot('create');
  await look('Wireframe');
  await shot('wireframe');
  await look('UV map');
  await shot('uv-map');
  await open('tractor');
  await look('Textured');
  await shot('tractor');
  await tab('Gallery');
  await shot('gallery');
} finally {
  await close();
}
console.log(problems.length ? problems.join('\n') : 'no page errors');
