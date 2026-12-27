/**
 * The whole way through the built app with the real engines, about 8 minutes:
 * sentence, picture, model, waiting line. stop.mjs covers stopping them.
 * node full.mjs <empty output folder>
 */
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { openApp, project } from './driver.mjs';

const out = resolve(process.argv[2]);
const home = join(out, 'home');
const LONGEST = 8 * 60_000;
const { app, page, problems, size, close } = await openApp(home, { port: 9335 });
let failed = 0;
const check = (name, ok, more = '') => {
  if (!ok) failed++;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${name} ${ok ? '' : more}`);
};
const shot = async (name) => {
  await page.waitForTimeout(400);
  await page.screenshot({ path: join(out, `${name}.png`) });
};
/** A picture under way has a folder but no item yet. */
const items = () => readdirSync(join(home, 'library')).map((id) => join(home, 'library', id, 'item.json'))
  .filter((file) => existsSync(file)).map((file) => JSON.parse(readFileSync(file)));
const now = () => page.locator('.job[data-state=working] .now').innerText();
const waitForStep = (text) => page.locator('.job[data-state=working] .now', { hasText: text }).waitFor({ timeout: LONGEST });

try {
  await size(1280, 800);
  await page.locator('#prompt').fill('A chunky red toy tractor with big black tyres');
  await page.keyboard.press('Control+Enter');
  await waitForStep('Making the picture');
  await page.waitForTimeout(5000);
  await shot('1-picture-working');
  await page.locator('.title', { hasText: 'tractor' }).waitFor({ timeout: 120_000 });
  await page.waitForTimeout(900);
  await shot('2-picture-done');

  const start = Date.now();
  await page.locator('.foot button').click();
  await waitForStep('Building the shape');
  await page.locator('#prompt').fill('A small wooden stool');
  await page.locator('button', { hasText: 'Make picture' }).click();
  await page.locator('.job[data-state=waiting]').waitFor();
  check('a second job waits', (await page.locator('.job').count()) === 2);
  await page.waitForTimeout(15_000);
  await shot('3-model-working');
  await size(430, 900);
  await shot('4-model-working-narrow');
  await size(1920, 1080);
  await shot('5-model-working-wide');
  await size(1280, 800);
  await page.locator('nav button', { hasText: 'Gallery' }).click();
  await shot('6-gallery-working');
  await page.locator('nav button', { hasText: 'Create' }).click();

  // Asks Windows to close the window, as the X does.
  execFileSync('taskkill', ['/PID', String(app.pid)]);
  await page.locator('dialog', { hasText: 'Stop and close?' }).waitFor();
  await shot('7-close-question');
  await page.locator('dialog button', { hasText: 'Cancel' }).click();
  check('the work goes on after not closing', (await now()).length > 0);

  let last = 0;
  let backwards = false;
  while (items().every((item) => !item.model)) {
    const value = await page.locator('.job progress').first().evaluate((e) => e.value);
    backwards ||= value < last;
    last = value;
    if (Date.now() - start > LONGEST) throw new Error('the model takes too long');
    await page.waitForTimeout(1000);
  }
  console.log(`     model after ${Math.round((Date.now() - start) / 1000)} s`);
  check('progress never went back', !backwards);
  const made = items().find((item) => item.model);
  console.log(`     ${JSON.stringify({ ...made.model, versions: made.model.versions.map((v) => v.off?.toFixed(1)) })}`);
  await page.locator('.versions label').first().waitFor();
  await page.waitForTimeout(2500);
  await shot('8-model-done');
  const folder = join(home, 'library', made.id);
  check('no raw meshes are left', !readdirSync(folder).some((file) => /t2(mesh|grid)$/.test(file)));

  await page.locator('nav button', { hasText: 'Gallery' }).click();
  await page.locator('.card').nth(1).waitFor({ timeout: 120_000 });
  await page.locator('.job').waitFor({ state: 'detached', timeout: 120_000 });
  await shot('9-gallery-after');
  // A picture from outside with a cluttered background, then a second model of the same picture.
  await page.locator('nav button', { hasText: 'Create' }).click();
  await page.evaluate((path) => window.__TAURI_INTERNALS__.invoke('add_picture', { path }), join(project, 'out/messy_picture.png'));
  await page.reload();
  await page.locator('nav button', { hasText: 'Gallery' }).click();
  await page.locator('.card', { hasText: 'messy_picture' }).locator('.open').click();
  await page.getByText('More options').click();
  for (const versions of [2, 1]) {
    await page.locator('select').first().selectOption(String(versions));
    const begun = Date.now();
    await page.locator('.foot button').click();
    await page.locator('.job').waitFor();
    await page.locator('.job').waitFor({ state: 'detached', timeout: LONGEST });
    await page.waitForTimeout(2500);
    console.log(`     ${versions} version(s) after ${Math.round((Date.now() - begun) / 1000)} s`);
    await shot(`10-own-picture-${versions}`);
  }
  const own = items().filter((item) => item.name === 'messy_picture');
  check('both models are kept', own.length === 2 && own.every((item) => item.model), JSON.stringify(own));
  check('one version needs no choice', !(await page.locator('.versions').isVisible()));

  problems.forEach((p) => check('page errors', false, p));
} finally {
  await close();
}
console.log(failed ? `${failed} FAILED` : 'all ok');
process.exit(failed ? 1 : 0);
