/**
 * Downloads the smallest set of AI files (0.5 GB) through the built app into a folder of its own,
 * stopping halfway to see that it continues. node download.mjs <empty output folder>
 */
import { existsSync, mkdirSync, statSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { openApp } from './driver.mjs';

const out = resolve(process.argv[2]);
mkdirSync(out, { recursive: true });
const models = join(out, 'models');
const file = join(models, 'cutout', 'birefnet_fp16.onnx');
const part = `${file}.part`;
const bytes = (path) => (existsSync(path) ? statSync(path).size : 0);
const { page, size, close } = await openApp(join(out, 'home'), { port: 9336, models });
let failed = 0;
const check = (name, ok, more = '') => {
  if (!ok) failed++;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${name} ${ok ? '' : more}`);
};
const row = page.locator('.rows li', { hasText: 'Background removal' });

try {
  await size(1280, 800);
  await page.locator('nav button', { hasText: 'Settings' }).click();
  await row.locator('button').click();
  while (bytes(part) < 30e6) await page.waitForTimeout(100);
  await page.waitForTimeout(500);
  await page.screenshot({ path: join(out, 'downloading-settings.png') });
  await page.locator('nav button', { hasText: 'Create' }).click();
  await page.waitForTimeout(400);
  await page.screenshot({ path: join(out, 'downloading-create.png') });
  await page.locator('nav button', { hasText: 'Settings' }).click();
  await page.locator('.job button', { hasText: 'Cancel' }).click();
  await page.locator('.job').waitFor({ state: 'detached' });
  const kept = bytes(part);
  await page.waitForTimeout(1000);
  check('cancelling stops the download and keeps what is there', kept > 0 && bytes(part) === kept);
  await row.locator('button', { hasText: 'Continue' }).click();
  await page.waitForTimeout(700);
  check('it continues instead of starting over', bytes(part) >= kept || existsSync(file), `${bytes(part)} after ${kept}`);
  await row.locator('.pill.good').waitFor({ timeout: 240_000 });
  check('the file is complete, checked and in place', bytes(file) === 489666272 && !existsSync(part));
  await page.screenshot({ path: join(out, 'downloaded.png') });
} finally {
  await close();
}
console.log(failed ? `${failed} FAILED` : 'all ok');
process.exit(failed ? 1 : 0);
