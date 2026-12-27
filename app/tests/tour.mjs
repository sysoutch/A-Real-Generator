/**
 * Screenshots of every page and state at four widths: node tour.mjs <empty output folder>
 * Checks on the way that nothing is cut off sideways and that the page reports no errors.
 */
import { mkdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { openApp } from './driver.mjs';
import { fillGallery } from './gallery.mjs';

const out = resolve(process.argv[2]);
mkdirSync(out, { recursive: true });
const SIZES = [[430, 900], [1280, 800], [1920, 1080], [2560, 1440]];
const LOOKS = ['Textured', 'Plain', 'Wireframe', 'UV map', 'Colour', 'Roughness', 'Metal'];
const found = [];

async function checkFits(page, name) {
  const wide = await page.evaluate(() => {
    const limit = innerWidth + 1;
    return [...document.querySelectorAll('button, h1, h2, p, input, label, img, code')]
      .filter((e) => e.checkVisibility() && (e.getBoundingClientRect().right > limit || e.getBoundingClientRect().left < -1))
      .map((e) => `${e.tagName} ${e.textContent.slice(0, 40)}`);
  });
  wide.forEach((element) => found.push(`${name}: cut off: ${element}`));
}

const home = join(out, 'home');
const ids = fillGallery(home);
const { page, problems, size, close } = await openApp(home);
const shot = async (name) => {
  await page.waitForTimeout(350);
  await checkFits(page, name);
  await page.screenshot({ path: join(out, `${name}.png`) });
};
const tab = (name) => page.locator('nav button', { hasText: name }).click();
const openItem = async (id) => {
  await tab('Gallery');
  await page.locator(`[data-id="${id}"] .open`).click();
  await page.waitForTimeout(1500);
};

try {
  for (const [width, height] of SIZES) {
    await size(width, height);
    if (width === SIZES[0][0]) await shot('430-create-empty');
    else if (width === 1280) { await page.reload(); await page.waitForSelector('nav'); await shot('1280-create-empty'); }
    await openItem(ids.lantern);
    await shot(`${width}-create-model`);
    await openItem(ids.picture1);
    await shot(`${width}-create-picture`);
    await tab('Gallery');
    await shot(`${width}-gallery`);
    await tab('Settings');
    await shot(`${width}-settings`);
  }
  await size(1280, 800);
  await openItem(ids.dragon);
  for (const look of LOOKS) {
    await page.locator('.tools label', { hasText: look }).click();
    await shot(`look-${look.replace(' ', '-').toLowerCase()}`);
  }
  await openItem(ids.final_chair);
  await page.getByText('More options').click();
  await page.locator('.panel .scroll').evaluate((e) => e.scrollTo(0, 9999));
  await shot('options-open');
  await tab('Gallery');
  await page.locator('input[type=search]').fill('nothing like this');
  await shot('gallery-no-match');
  await page.locator('input[type=search]').fill('');
  await page.locator(`[data-id="${ids.final_chair}"]`).hover();
  await page.locator(`[data-id="${ids.final_chair}"] .more button`).first().click();
  await shot('dialog-rename');
  await page.keyboard.press('Escape');
  await page.locator(`[data-id="${ids.final_chair}"]`).hover();
  await page.locator(`[data-id="${ids.final_chair}"] .more button`).last().click();
  await shot('dialog-delete');
  await page.keyboard.press('Escape');
} finally {
  await close();
}

const fresh = await openApp(join(out, 'home-new'), { models: join(out, 'no-models') });
try {
  for (const [width, height] of SIZES.slice(0, 2)) {
    await fresh.size(width, height);
    for (const name of ['Create', 'Gallery', 'Settings']) {
      await fresh.page.locator('nav button', { hasText: name }).click();
      await fresh.page.waitForTimeout(400);
      await checkFits(fresh.page, `new ${width} ${name}`);
      await fresh.page.screenshot({ path: join(out, `new-${width}-${name.toLowerCase()}.png`) });
    }
  }
} finally {
  await fresh.close();
}
found.push(...[...problems, ...fresh.problems].map((text) => `page error: ${text}`));
writeFileSync(join(out, 'findings.txt'), found.join('\n'));
console.log(found.length ? found.join('\n') : 'nothing cut off, no page errors');
