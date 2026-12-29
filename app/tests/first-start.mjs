/**
 * The first start of a release, with the real downloads (1.1 GB): the window says what is missing, fetches
 * the engine files at a click, and then makes a picture from a sentence and a Fast model from it.
 * The big model files are only linked from the project, so this takes minutes instead of an hour.
 * PROGRAM=<unpacked release>/a-real-generator.exe node first-start.mjs <empty output folder on the project's drive>
 */
import { cpSync, existsSync, linkSync, mkdirSync, readdirSync, statSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { openApp, project } from './driver.mjs';

const out = resolve(process.argv[2]);
const [models, home] = [join(out, 'models'), join(out, 'home')];
const LONGEST = 15 * 60_000;
for (const name of readdirSync(join(project, 'models'), { recursive: true })) {
  const [from, to] = [join(project, 'models', name), join(models, name)];
  if (!statSync(from).isFile() || !/^(trellis|cutout|image)\b/.test(name)) continue;
  mkdirSync(dirname(to), { recursive: true });
  try { linkSync(from, to); } catch { cpSync(from, to); }
}
const { page, problems, size, close } = await openApp(home, { port: 9342, models });
const shot = (name) => page.screenshot({ path: join(out, `${name}.png`) });
const overview = () => page.evaluate(() => window.__TAURI_INTERNALS__.invoke('overview'));
let failed = 0;
const check = (name, ok, more = '') => {
  if (!ok) failed++;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${name} ${ok ? '' : more}`);
};
/** Waits until no work is left and returns the jobs. */
async function settled() {
  const start = Date.now();
  for (;;) {
    await page.waitForTimeout(500);
    const { jobs } = await overview();
    if (!jobs.some((job) => job.state === 'waiting' || job.state === 'working')) {
      console.log(`     ${Math.round((Date.now() - start) / 1000)} s`);
      return jobs;
    }
    if (Date.now() - start > LONGEST) throw new Error('this takes too long');
  }
}

try {
  await size(1280, 800);
  const needed = (await overview()).packs.filter((pack) => !pack.ready).map((pack) => pack.id);
  check('only the engine files are missing', needed.join() === 'picture,graphics', needed.join());
  await page.waitForTimeout(1000);
  await shot('1-first-start');
  check('no model can be made yet', await page.locator('button', { hasText: 'Make 3D model' }).isDisabled());
  await page.locator('nav button', { hasText: 'Settings' }).click();
  await page.waitForTimeout(400);
  await shot('2-settings');
  await page.locator('nav button', { hasText: 'Create' }).click();
  await page.locator('.setup button', { hasText: 'Download' }).click();
  await page.waitForTimeout(4000);
  await shot('3-downloading');
  const downloads = await settled();
  check('both downloads worked', downloads.every((job) => job.state === 'done'), JSON.stringify(downloads));
  check('everything is ready', (await overview()).packs.every((pack) => pack.ready));
  check('no archive is left behind', !existsSync(join(models, 'unpack')) || readdirSync(join(models, 'unpack')).length === 0);

  await page.locator('#prompt').fill('A red vintage telephone');
  await page.locator('button', { hasText: 'Make picture' }).click();
  const [picture] = (await settled()).filter((job) => job.kind === 'picture');
  check('a sentence becomes a picture', picture?.state === 'done', JSON.stringify(picture));
  await page.waitForTimeout(1500);
  await shot('4-picture');
  await page.locator('button', { hasText: 'Make 3D model' }).click();
  const [model] = (await settled()).filter((job) => job.kind === 'model');
  check('the picture becomes a model', model?.state === 'done', JSON.stringify(model));
  await page.waitForTimeout(3000);
  await shot('5-model');
  check('the page reported no errors', problems.length === 0, problems.join('\n'));
} finally {
  await close();
}
console.log(failed ? `${failed} FAILED` : 'all ok');
process.exit(failed ? 1 : 0);
