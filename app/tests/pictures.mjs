/**
 * Every way to bring a picture, with every format, about half a minute:
 * the picture and folder dialogs, dropping, pasting and wrong files.
 * node pictures.mjs <empty output folder>
 * Dropping starts where Windows hands the file names to the page: a real drag needs somebody's mouse.
 */
import { execFile } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { promisify } from 'node:util';
import { openApp, project } from './driver.mjs';

const out = resolve(process.argv[2]);
const home = join(out, 'home');
const samples = join(project, 'crates/cutout/tests/pictures');
const PASTE_LIMIT = 3000; // ms for a photo of 12 megapixels
const { app, page, problems, size, close } = await openApp(home, { port: 9338 });
let failed = 0;
const check = (name, ok, more = '') => {
  if (!ok) failed++;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${name} ${ok ? '' : more}`);
};
const shot = (name) => page.screenshot({ path: join(out, `${name}.png`) });
const tab = (name) => page.locator('nav button', { hasText: name }).click();
const run = promisify(execFile);
const answer = async (kind, file) => (await run('pwsh', ['-NoProfile', '-File', join(project, 'app/tests/answer-dialog.ps1'),
  '-ProcessId', String(app.pid), '-Kind', kind, '-File', file])).stdout;
const drag = (type, paths) => page.evaluate(([event, payload]) => window.__TAURI_INTERNALS__.invoke('plugin:event|emit', { event, payload }),
  [`tauri://drag-${type}`, { paths, position: { x: 600, y: 400 } }]);
const titled = (name) => page.locator('.title', { hasText: name }).waitFor();
const items = (folder = join(home, 'library')) => readdirSync(folder).filter((id) => existsSync(join(folder, id, 'item.json')));
const pictureSize = (id) => { // from the PNG's header
  const png = readFileSync(join(home, 'library', id, 'picture.png'));
  return `${png.readUInt32BE(16)}x${png.readUInt32BE(20)}`;
};
const newest = () => items().sort().at(-1);

try {
  await size(1280, 800);
  const umlaut = join(out, 'Mein Stuhl ü & Co.heic');
  copyFileSync(join(samples, 'iphone.heic'), umlaut);

  await page.locator('button', { hasText: 'Choose a picture' }).click();
  const told = await answer('open', umlaut);
  check('the picture dialog stays in front of the window', told.includes('window: True'), told);
  await titled('Mein Stuhl ü & Co');
  check('an iPhone photo from the dialog stands upright', pictureSize(newest()) === '64x96', pictureSize(newest()));

  await drag('enter', [umlaut]);
  await page.locator('.drop').waitFor();
  await shot('dropping');
  await drag('leave', []);
  check('dragging away again hides the hint', !(await page.locator('.drop').isVisible()));
  for (const name of ['halves.heic', 'halves.avif', 'halves.gif', 'sideways.tif']) {
    const before = items().length;
    await drag('drop', [join(samples, name)]);
    await page.waitForFunction(() => true);
    for (let i = 0; i < 40 && items().length === before; i++) await page.waitForTimeout(100);
    check(`${name} can be dropped`, items().length === before + 1);
  }
  const before = items().length;
  await drag('drop', [join(samples, 'halves.heic'), join(samples, 'halves.gif')]);
  for (let i = 0; i < 40 && items().length < before + 2; i++) await page.waitForTimeout(100);
  check('two dropped pictures both arrive', items().length === before + 2);

  await drag('enter', []);
  check('no hint for a drag without a file', !(await page.locator('.drop').isVisible()));
  await drag('drop', []);
  await page.locator('.toast', { hasText: 'Copy the picture' }).waitFor();
  await shot('drop-without-file');
  const kept = readdirSync(join(home, 'library')).length;
  writeFileSync(join(out, 'notes.heic'), 'hello');
  mkdirSync(join(out, 'a folder'), { recursive: true });
  for (const name of ['notes.heic', 'a folder']) {
    await drag('drop', [join(out, name)]);
    await page.locator('.toast.problem', { hasText: name }).waitFor();
  }
  await shot('refused');
  check('refused files leave nothing in the gallery', readdirSync(join(home, 'library')).length === kept);

  // Pasting: a copied file keeps its name; a big photo must not make the window hang.
  const paste = (name, type, base64) => page.evaluate(async ([name, type, base64]) => {
    let blob;
    if (base64) blob = new Blob([Uint8Array.from(atob(base64), (c) => c.charCodeAt(0))]);
    else {
      const canvas = Object.assign(document.createElement('canvas'), { width: 4000, height: 3000 });
      const pen = canvas.getContext('2d');
      for (let i = 0; i < 3000; i++) {
        pen.fillStyle = `hsl(${(i * 47) % 360} 60% ${20 + (i % 60)}%)`;
        pen.fillRect((i * 733) % 4000, (i * 397) % 3000, 260, 170);
      }
      blob = await new Promise((done) => canvas.toBlob(done, 'image/jpeg', 1));
    }
    const data = new DataTransfer();
    data.items.add(new File([blob], name, { type }));
    window.pastedAt = performance.now();
    document.dispatchEvent(new ClipboardEvent('paste', { clipboardData: data, bubbles: true }));
    return blob.size;
  }, [name, type, base64]);
  await paste('Küche 50%.heic', '', readFileSync(join(samples, 'iphone.heic')).toString('base64'));
  await titled('Küche 50%');
  check('a pasted iPhone photo stands upright', pictureSize(newest()) === '64x96', pictureSize(newest()));
  const bytes = await paste('image.png', 'image/jpeg');
  await page.locator('.title', { hasText: 'Pasted picture' }).waitFor({ timeout: 60_000 });
  const took = Math.round(await page.evaluate(() => performance.now() - window.pastedAt));
  console.log(`     pasting ${(bytes / 1e6).toFixed(1)} MB took ${took} ms`);
  check('a big photo pastes quickly', took < PASTE_LIMIT);

  // The folder dialog, for the gallery.
  const elsewhere = join(out, 'Neue Galerie ü');
  mkdirSync(elsewhere, { recursive: true });
  await tab('Settings');
  await page.locator('.rows li', { hasText: 'Gallery' }).locator('button').click();
  const folderTold = await answer('folder', elsewhere);
  check('the folder dialog stays in front of the window', folderTold.includes('window: True'), folderTold);
  await page.locator('.toast', { hasText: 'Folder changed' }).waitFor();
  check('the folder is saved', JSON.parse(readFileSync(join(home, 'settings.json'))).library_folder === elsewhere);
  await shot('folder-changed');
  await drag('drop', [umlaut]);
  await titled('Mein Stuhl');
  check('new pictures go to the new folder', items(elsewhere).length === 1);
  const seen = await page.evaluate(() => fetch(document.querySelector('.panel img').src).then((r) => r.ok));
  check('and the window can show them', seen);

  problems.forEach((p) => check('page errors', false, p));
} finally {
  await close();
}
console.log(failed ? `${failed} FAILED` : 'all ok');
process.exit(failed ? 1 : 0);
