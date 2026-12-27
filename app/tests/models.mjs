/**
 * Makes a model from each given picture through the window with the real engines, and prints every
 * step as it happens. A Fast model takes a few minutes, a Fine one much longer.
 * node models.mjs <output folder> <fast|fine> <colour versions> <picture>...
 */
import { execFile } from 'node:child_process';
import { basename, extname, join, resolve } from 'node:path';
import { promisify } from 'node:util';
import { openApp } from './driver.mjs';

const [folder, quality, versions, ...pictures] = process.argv.slice(2);
const out = resolve(folder);
const LONGEST = 30 * 60_000;
const LOOK = 1000; // ms between looks at the graphics memory and the step
const { page, problems, size, close } = await openApp(join(out, 'home'), { port: 9340 });
const call = (command, input) => page.evaluate(([c, i]) => window.__TAURI_INTERNALS__.invoke(c, i), [command, input]);
const memory = async () => Number((await promisify(execFile)('nvidia-smi', ['--query-gpu=memory.used', '--format=csv,noheader,nounits'])).stdout);
let failed = 0;

try {
  await size(1280, 800);
  for (const picture of pictures) {
    const name = basename(picture, extname(picture));
    const item = await call('add_picture', { path: resolve(picture) });
    const { settings } = await call('overview');
    const recipe = { ...settings.recipe, quality, versions: Number(versions) };
    const start = Date.now();
    const id = await call('submit', { request: { kind: 'model', item: item.id, recipe, seed: 1 } });
    let step = '', peak = 0, job;
    do {
      await new Promise((done) => setTimeout(done, LOOK));
      peak = Math.max(peak, await memory());
      job = (await call('overview')).jobs.find((j) => j.id === id);
      const now = job && JSON.stringify(job.steps?.[job.step] ?? job.step);
      if (job && now !== step) console.log(`${name} ${quality}: ${Math.round((Date.now() - start) / 1000)} s, ${step = now}`);
    } while (job && (job.state === 'waiting' || job.state === 'working') && Date.now() - start < LONGEST);
    const seconds = Math.round((Date.now() - start) / 1000);
    const made = (await call('overview')).items.find((i) => i.id === item.id);
    if (!made?.model) {
      failed++;
      console.log(`FAIL ${name}: ${JSON.stringify(job)}`);
      continue;
    }
    console.log(`ok   ${name} ${quality}: ${seconds} s, peak ${peak} MiB, ${made.model.triangles} triangles, ${made.model.uv_pieces} UV pieces, folder ${item.id}`);
    await page.reload();
    await page.locator('nav button', { hasText: 'Gallery' }).click();
    await page.locator(`[data-id="${item.id}"] .open`).click();
    await page.waitForTimeout(2500);
    await page.screenshot({ path: join(out, `${name}-${quality}.png`) });
  }
  problems.forEach((p) => console.log('page error:', p));
} finally {
  await close();
}
process.exit(failed ? 1 : 0);
