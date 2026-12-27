/**
 * Stops the real engines in every way, about 1 minute: cancelling, and closing the app while it works.
 * node stop.mjs <empty output folder>
 */
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { openApp } from './driver.mjs';
import { fillGallery } from './gallery.mjs';

const out = resolve(process.argv[2]);
const home = join(out, 'home');
const library = join(home, 'library');
const ENGINES = ['sd-cli.exe', 't2_generate.exe', 't2_texture.exe', 'mesh-finish.exe', 'cutout.exe'];
const ids = fillGallery(home);
const { app, page, problems, size, close } = await openApp(home, { port: 9337 });
let failed = 0;
const check = (name, ok, more = '') => {
  if (!ok) failed++;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${name} ${ok ? '' : more}`);
};
const running = () => {
  const list = execFileSync('tasklist', ['/FO', 'CSV', '/NH'], { encoding: 'utf8' });
  return ENGINES.filter((name) => list.includes(`"${name}"`));
};
const item = () => readFileSync(join(library, ids.lantern, 'item.json'), 'utf8');
const waitForStep = (text) => page.locator('.job[data-state=working] .now', { hasText: text }).waitFor({ timeout: 60_000 });

try {
  await size(1280, 800);
  await page.locator('nav button', { hasText: 'Gallery' }).click();
  await page.locator(`[data-id="${ids.lantern}"] .open`).click();
  const before = item();
  const files = readdirSync(library).length;

  // Another model of the same picture: cancelled while the engine works.
  await page.locator('.foot button').click();
  await waitForStep('Building the shape');
  await page.waitForTimeout(6000);
  check('the 3D engine is running', running().includes('t2_generate.exe'), running());
  await page.locator('.job button', { hasText: 'Cancel' }).click();
  await page.locator('.job').waitFor({ state: 'detached' });
  await page.waitForTimeout(500);
  check('cancelling ends the engine', running().length === 0, running());
  check('the finished model is untouched', item() === before);
  await page.screenshot({ path: join(out, 'cancelled.png') });
  await page.locator('nav button', { hasText: 'Gallery' }).click();
  await page.screenshot({ path: join(out, 'gallery-after-cancel.png') });
  check('a cancelled second model leaves nothing in the gallery', readdirSync(library).length === files, readdirSync(library).length - files);
  await page.locator('nav button', { hasText: 'Create' }).click();

  await page.locator('#prompt').fill('A blue clay vase');
  await page.locator('button', { hasText: 'Make picture' }).click();
  await waitForStep('Making the picture');
  await page.waitForTimeout(2500);
  check('the picture engine is running', running().includes('sd-cli.exe'), running());
  execFileSync('taskkill', ['/PID', String(app.pid)]); // asks Windows to close the window, as the X does
  await page.locator('dialog button', { hasText: 'Stop and close' }).click();
  await new Promise((done) => (app.exitCode !== null ? done() : app.once('exit', done)));
  check('closing ends the engines too', running().length === 0, running());
  check('the half-made picture is gone', readdirSync(library).every((id) => existsSync(join(library, id, 'item.json'))));
  problems.forEach((p) => check('page errors', false, p));
} finally {
  await close();
}
console.log(failed ? `${failed} FAILED` : 'all ok');
process.exit(failed ? 1 : 0);
