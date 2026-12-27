/**
 * Uses the built app like a person would: mouse, wheel, keyboard, paste, wrong files.
 * node clicks.mjs <empty output folder>. Stops short of the slow engine runs, which full.mjs does.
 */
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { openApp, project } from './driver.mjs';
import { fillGallery } from './gallery.mjs';

const out = resolve(process.argv[2]);
const home = join(out, 'home');
const ids = fillGallery(home);
const item = (id) => JSON.parse(readFileSync(join(home, 'library', id, 'item.json')));
const { app, page, problems, size, close } = await openApp(home, { port: 9334 });
let failed = 0;
const check = (name, ok, more = '') => {
  if (!ok) failed++;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${name} ${ok ? '' : more}`);
};
const shot = (name) => page.screenshot({ path: join(out, `${name}.png`) });
const tab = (name) => page.locator('nav button', { hasText: name }).click();
const card = (id) => page.locator(`[data-id="${id}"]`);
const pixels = () => page.locator('.canvas canvas').screenshot();
const open = async (id) => {
  await tab('Gallery');
  await card(id).locator('.open').click();
  await page.waitForTimeout(1500);
};
const call = (command, input) => page.evaluate(([c, i]) => window.__TAURI_INTERNALS__.invoke(c, i), [command, input]);

try {
  await size(1280, 800);

  await open(ids.lantern);
  check('versions show', (await page.locator('.versions label').count()) === 4);
  await open(ids.picture0);
  check('a picture shows no versions', !(await page.locator('.versions').isVisible()));
  await open(ids.lantern);
  check('versions show again after coming back', (await page.locator('.versions label').count()) === 4);

  const before = await pixels();
  await page.locator('.versions label').nth(2).click();
  await page.waitForTimeout(1200);
  check('picking a version is saved', item(ids.lantern).model.chosen === 2);
  check('picking a version changes the model', !before.equals(await pixels()));
  await page.keyboard.press('ArrowLeft');
  await page.waitForTimeout(1200);
  check('arrow keys pick versions', item(ids.lantern).model.chosen === 1);

  const still = await pixels();
  await page.mouse.move(800, 400);
  await page.mouse.down();
  await page.mouse.move(950, 420, { steps: 8 });
  await page.mouse.up();
  await page.waitForTimeout(900);
  const turned = await pixels();
  check('dragging turns the model', !still.equals(turned));
  await page.mouse.wheel(0, -400);
  await page.waitForTimeout(900);
  const near = await pixels();
  check('the wheel zooms', !turned.equals(near));
  let resting = near;
  for (let i = 0; i < 8; i++) {
    await page.waitForTimeout(400);
    const next = await pixels();
    if (next.equals(resting)) break;
    resting = next;
  }
  check('the picture comes to rest', resting.equals(await pixels()));
  await page.locator('.canvas canvas').focus();
  await page.keyboard.press('ArrowRight');
  await page.waitForTimeout(300);
  check('arrow keys turn the model', !resting.equals(await pixels()));
  await page.locator('[aria-label="Reset view"]').click();
  await page.locator('[aria-label="Switch to even light"]').click();
  await page.waitForTimeout(700);
  await shot('even-light');
  check('the light button says what it does next', await page.locator('[aria-label="Switch to studio light"]').isVisible());

  await page.locator('.tools label', { hasText: 'UV map' }).click();
  await page.mouse.move(850, 350);
  await page.mouse.wheel(0, -900);
  await page.waitForTimeout(200);
  await shot('uv-zoomed');
  check('the map zooms', /scale\([2-9]/.test(await page.locator('.maps canvas').getAttribute('style')));

  await page.locator('.title').click();
  await page.keyboard.type('Neue Lampe ü');
  await page.keyboard.press('Enter');
  await page.waitForTimeout(500);
  check('renaming works with the keyboard', item(ids.lantern).name === 'Neue Lampe ü');
  check('the title shows the new name', (await page.locator('.title').innerText()).includes('Neue Lampe ü'));

  const target = join(out, 'saved ü.glb');
  await page.locator('button', { hasText: 'Save model' }).click();
  const answer = join(project, 'app/tests/answer-save-dialog.ps1');
  const told = execFileSync('pwsh', ['-NoProfile', '-File', answer, '-ProcessId', String(app.pid), '-File', target], { encoding: 'utf8' });
  check('the save dialog suggests the name', told.includes('Neue Lampe'), told);
  check('the save dialog stays in front of the window', told.includes('window: True'), told);
  await page.locator('.toast', { hasText: 'Saved' }).waitFor();
  await shot('saved');
  const chosen = join(home, 'library', ids.lantern, `${item(ids.lantern).model.chosen}.glb`);
  check('the saved file is the chosen version', readFileSync(target).equals(readFileSync(chosen)));

  await page.getByText('More options').click();
  await page.locator('select').nth(1).selectOption('25000');
  await page.waitForTimeout(400);
  check('options are remembered', JSON.parse(readFileSync(join(home, 'settings.json'))).recipe.triangles === 25000);

  await tab('Gallery');
  await page.locator('input[type=search]').fill('LAMPE');
  check('search ignores case', (await page.locator('.card').count()) === 1);
  await page.locator('input[type=search]').fill('');
  await page.locator('.gallery label', { hasText: 'Pictures' }).click();
  check('the filter shows pictures only', (await page.locator('.card').count()) === 2);
  await page.locator('.gallery label', { hasText: 'All' }).click();
  await size(430, 700);
  await page.mouse.move(200, 400);
  await page.mouse.wheel(0, 500);
  await page.waitForTimeout(400);
  check('the gallery scrolls with the wheel', (await page.locator('.gallery').evaluate((e) => e.scrollTop)) > 100);
  await tab('Create');
  await page.mouse.move(200, 640);
  await page.mouse.wheel(0, 700);
  await page.waitForTimeout(400);
  check('Create scrolls with the wheel in a narrow window', (await page.locator('.create').evaluate((e) => e.scrollTop)) > 100);
  await shot('narrow-scrolled');
  await size(1280, 800);

  await call('add_picture', { path: join(project, 'README.md') }).then(
    () => check('a text file is refused', false), (e) => check('a text file is refused', String(e).length > 5, e));
  await call('delete_item', { id: '..\\..' }).then(
    () => check('paths outside the gallery are refused', false), () => check('paths outside the gallery are refused', true));

  await tab('Create');
  await page.evaluate(async (url) => {
    const canvas = Object.assign(document.createElement('canvas'), { width: 300, height: 200 });
    canvas.getContext('2d').fillRect(50, 50, 100, 100);
    const file = new File([await new Promise((done) => canvas.toBlob(done))], 'image.png', { type: 'image/png' });
    const data = new DataTransfer();
    data.items.add(file);
    document.dispatchEvent(new ClipboardEvent('paste', { clipboardData: data, bubbles: true }));
  });
  await page.waitForTimeout(1200);
  check('a pasted picture becomes the current one', (await page.locator('.title').innerText()).includes('Pasted picture'));

  const count = readdirSync(join(home, 'library')).length;
  await tab('Gallery');
  const pasted = page.locator('.card', { hasText: 'Pasted picture' });
  await pasted.hover();
  await pasted.locator('.more button').last().click();
  await page.locator('dialog button', { hasText: 'Delete' }).click();
  await pasted.waitFor({ state: 'detached' });
  check('deleting removes the folder', readdirSync(join(home, 'library')).length === count - 1);

  // A picture file that is broken on disk makes the real cut-out program fail.
  writeFileSync(join(home, 'library', ids.picture0, 'picture.png'), 'broken');
  await open(ids.dragon);
  await call('submit', { request: { kind: 'model', item: ids.picture0, recipe: item(ids.dragon).model.recipe, seed: 1 } });
  await page.waitForSelector('.job[data-state=failed]');
  await page.waitForTimeout(300);
  await shot('job-failed');
  await page.locator('.job button', { hasText: 'Details' }).click();
  await page.waitForTimeout(200);
  await shot('job-details');
  check('failure details show the program\'s last lines', (await page.locator('dialog pre').innerText()).length > 10);
  await page.keyboard.press('Escape');
  await page.locator('.job [aria-label="Dismiss"]').click();
  await page.waitForTimeout(300);
  check('a dismissed failure goes away', (await page.locator('.job').count()) === 0);

  for (let i = 0; i < 12; i++) {
    await page.keyboard.press('Tab');
    const seen = await page.evaluate(() => document.activeElement.checkVisibility());
    if (!seen) check(`Tab ${i + 1} lands on something visible`, false, await page.evaluate(() => document.activeElement.outerHTML.slice(0, 90)));
  }
  await shot('keyboard-focus');
  check('no pasted files are left behind', !existsSync(join(home, 'Pasted picture.png')));
  problems.filter((p) => !p.includes('picture.png')).forEach((p) => check('page errors', false, p));
} finally {
  await close();
}
console.log(failed ? `${failed} FAILED` : 'all ok');
process.exit(failed ? 1 : 0);
