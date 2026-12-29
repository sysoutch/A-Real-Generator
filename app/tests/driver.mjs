/**
 * Opens the real, built app with a gallery of its own and hands back its page to click through.
 * The user's own gallery and settings are never touched.
 */
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright-core';

export const project = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
/** `quick` rebuilds in seconds; the last check before a commit uses `release`. PROGRAM opens another one, such as an unpacked release. */
const PROGRAM = process.env.PROGRAM ?? join(project, 'target', process.env.PROFILE ?? 'quick', 'a-real-generator.exe');
const START_TIME = 20_000;

/** `models`: the real files by default, or an empty folder to see the app as on the first start. */
export async function openApp(home, { port = 9333, models = join(project, 'models') } = {}) {
  mkdirSync(join(home, 'library'), { recursive: true });
  mkdirSync(models, { recursive: true });
  if (!existsSync(join(home, 'settings.json'))) {
    writeFileSync(join(home, 'settings.json'), JSON.stringify({ models_folder: resolve(models), library_folder: join(home, 'library') }));
  }
  const app = spawn(PROGRAM, [], {
    env: {
      ...process.env,
      REAL_GENERATOR_HOME: home,
      WEBVIEW2_USER_DATA_FOLDER: join(home, 'webview'),
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}`,
    },
  });
  const start = Date.now();
  let browser;
  while (!browser) {
    browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`).catch(() => null);
    if (!browser && Date.now() - start > START_TIME) {
      app.kill();
      throw new Error('the app did not open');
    }
  }
  const page = browser.contexts()[0].pages()[0];
  const problems = [];
  page.on('console', (message) => message.type() === 'error' && problems.push(message.text()));
  page.on('pageerror', (error) => problems.push(String(error)));
  page.setDefaultTimeout(5000);
  await page.waitForSelector('nav');
  return {
    app, page, problems,
    /** Shows the page as if the window had this size. */
    size: (width, height) => page.setViewportSize({ width, height }),
    close: async () => {
      await browser.close().catch(() => {});
      app.kill();
    },
  };
}
