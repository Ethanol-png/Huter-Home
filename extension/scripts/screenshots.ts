/**
 * Takes the pictures for the store listings from the build in dist/chromium, into docs/store/images.
 * Set HU_CHROMIUM to use your own Chromium.
 *
 *   node scripts/screenshots.ts
 */
import { mkdir } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { chromium, type Page } from '@playwright/test';
import { copyExtension, openOwnPage } from '../test/e2e/fixtures.ts';

const IMAGES = new URL('../docs/store/images/', import.meta.url);
const MESSAGE = `AusPost: your parcel is on hold because of an unpaid customs fee of $2.99.
Pay within 24 hours or it will be returned: https://auspost-redelivery.example/pay`;

const extension = await copyExtension();
const context = await chromium.launchPersistentContext('', {
  ...(process.env.HU_CHROMIUM ? { executablePath: process.env.HU_CHROMIUM } : { channel: 'chromium' }),
  headless: true,
  colorScheme: 'dark',
  viewport: { width: 1280, height: 800 },
  args: [`--disable-extensions-except=${extension.folder}`, `--load-extension=${extension.folder}`, '--host-resolver-rules=MAP * ~NOTFOUND'],
});
await mkdir(IMAGES, { recursive: true });
const save = (page: Page, name: string) => page.screenshot({ path: fileURLToPath(new URL(`${name}.png`, IMAGES)) });
try {
  const page = await openOwnPage(context, extension.folder);
  const open = (path: string) => page.goto(new URL(path, page.url()).href);

  await open('blocked.html?url=https://my-bank-login.example/&why=phishing');
  await save(page, '1-blocked');

  await open('blocked.html?url=https://paypa1.com/&why=lookalike');
  await save(page, '2-copied-address');

  await open('check.html');
  await page.locator('#message').fill(MESSAGE);
  await page.locator('#form button').click();
  await page.locator('#result').waitFor();
  // A little smaller, so that the whole answer fits.
  await page.evaluate(() => {
    document.body.style.zoom = '0.84';
    scrollTo(0, 0);
  });
  await page.mouse.move(0, 0);
  await save(page, '3-scam-check');

  await open('options.html');
  await page.locator('input').first().waitFor();
  await save(page, '4-settings');
} finally {
  await context.close();
  await extension.remove();
}
