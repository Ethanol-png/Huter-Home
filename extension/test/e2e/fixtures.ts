import { createHash } from 'node:crypto';
import { cp, mkdtemp, realpath, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium, expect, test as base, type BrowserContext, type Page } from '@playwright/test';
import { startSites, type Sites } from '../sites/server.ts';

const BUILT = fileURLToPath(new URL('../../dist/chromium', import.meta.url));

export interface Guard {
  id: string;
  /** One of Hüter Guard's own pages, for calling browser functions a web page doesn't have. */
  own: Page;
  page(path: string): string;
}

/** Chromium derives the id of an unpacked extension from its folder. */
const extensionId = (folder: string) =>
  [...createHash('sha256').update(folder).digest('hex').slice(0, 32)]
    .map((digit) => String.fromCharCode(97 + parseInt(digit, 16)))
    .join('');

/** Chromium writes files of its own into the folder of an unpacked extension, so browsers can't share one. */
export async function copyExtension(): Promise<{ folder: string; remove(): Promise<void> }> {
  const folder = await mkdtemp(join(await realpath(tmpdir()), 'hueter-guard-'));
  await cp(BUILT, folder, { recursive: true });
  return { folder, remove: () => rm(folder, { recursive: true }) };
}

/** Opens one of Hüter Guard's own pages once it has finished setting up after the browser starts. */
export async function openOwnPage(context: BrowserContext, extension: string): Promise<Page> {
  const own = await context.newPage();
  // Registering the cookie script is the last step.
  await expect(async () => {
    await own.goto(`chrome-extension://${extensionId(extension)}/check.html`);
    expect(await own.evaluate(async () => (await chrome.scripting.getRegisteredContentScripts()).length)).toBe(1);
  }).toPass({ timeout: 10_000, intervals: [100] });
  return own;
}

/** A fresh browser with the extension installed, and local stand-ins for every *.test site. */
export const test = base.extend<{ sites: Sites; context: BrowserContext; guard: Guard }, { extension: string }>({
  extension: [
    async ({}, use) => {
      const { folder, remove } = await copyExtension();
      await use(folder);
      await remove();
    },
    { scope: 'worker' },
  ],
  sites: async ({}, use) => {
    const sites = await startSites();
    await use(sites);
    sites.close();
  },
  context: async ({ extension, sites }, use) => {
    const browser = process.env.GUARD_BROWSER;
    const context = await chromium.launchPersistentContext('', {
      ...(browser ? { executablePath: browser } : { channel: 'chromium' }),
      headless: true,
      args: [
        `--disable-extensions-except=${extension}`,
        `--load-extension=${extension}`,
        // Nothing in these tests may reach the internet.
        `--host-resolver-rules=MAP *:80 127.0.0.1:${sites.port}, MAP * ~NOTFOUND, EXCLUDE 127.0.0.1`,
        '--no-proxy-server',
      ],
    });
    await use(context);
    await context.close();
  },
  guard: [
    async ({ context, extension }, use) => {
      const id = extensionId(extension);
      await use({ id, own: await openOwnPage(context, extension), page: (path) => `chrome-extension://${id}/${path}` });
    },
    { auto: true },
  ],
});

export { expect } from '@playwright/test';
