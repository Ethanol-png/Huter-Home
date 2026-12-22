/**
 * Checks a build with real lists, using the browser's own rule engine: well-known sites open, and
 * sites on the list don't. Nothing is loaded from the internet.
 */
import { readFile, writeFile } from 'node:fs/promises';
import { chromium, expect, test, type Page } from '@playwright/test';
import { parseHosts, parsePopular, VERY_POPULAR } from '../../scripts/compile-lists.ts';
import { unzipFirst } from '../../scripts/zip.ts';
import { copyExtension, openOwnPage } from '../e2e/fixtures.ts';

const CACHE = new URL('../../lists/cache/', import.meta.url);
const SAMPLE_SIZE = 500;

let guard: { own: Page; close(): Promise<void> };

test.beforeAll(async () => {
  const extension = await copyExtension();
  const about = JSON.parse(await readFile(`${extension.folder}/lists/about.json`, 'utf8')) as { sample: boolean };
  if (about.sample) throw new Error('This needs a build with real lists: pnpm lists && pnpm build:release');
  // Asking the browser which rule matches an address needs a permission that the real extension doesn't have.
  const file = `${extension.folder}/manifest.json`;
  const manifest = JSON.parse(await readFile(file, 'utf8')) as { permissions: string[] };
  await writeFile(file, JSON.stringify({ ...manifest, permissions: [...manifest.permissions, 'declarativeNetRequestFeedback'] }));

  const browser = process.env.GUARD_BROWSER;
  const context = await chromium.launchPersistentContext('', {
    ...(browser ? { executablePath: browser } : { channel: 'chromium' }),
    headless: true,
    args: [`--disable-extensions-except=${extension.folder}`, `--load-extension=${extension.folder}`, '--host-resolver-rules=MAP * ~NOTFOUND'],
  });
  guard = {
    own: await openOwnPage(context, extension.folder),
    close: async () => {
      await context.close();
      await extension.remove();
    },
  };
});
test.afterAll(() => guard?.close());

/** The addresses that the rules block or that Hüter Guard would warn about. */
function stopped(addresses: string[]): Promise<string[]> {
  return guard.own.evaluate(async (urls) => {
    const found: string[] = [];
    for (const url of urls) {
      const { matchedRules } = await chrome.declarativeNetRequest.testMatchOutcome({ url, type: 'main_frame' as chrome.declarativeNetRequest.ResourceType });
      const { verdict } = await chrome.runtime.sendMessage({ type: 'page-status', url });
      if (matchedRules.length > 0 || verdict.level === 'danger' || verdict.level === 'warning') found.push(url);
    }
    return found;
  }, addresses);
}

test(`the ${VERY_POPULAR} most popular sites open`, async () => {
  const file = await readFile(new URL('popular', CACHE));
  const sites = parsePopular(file.subarray(0, 2).toString() === 'PK' ? unzipFirst(file) : file.toString(), VERY_POPULAR);
  expect(sites).toHaveLength(VERY_POPULAR);
  expect(await stopped(sites.flatMap((site) => [`https://${site}/`, `https://www.${site}/`]))).toEqual([]);
});

test(`${SAMPLE_SIZE} sites from the phishing list don't`, async () => {
  const hosts = parseHosts(await readFile(new URL('phishing-database', CACHE), 'utf8'));
  const step = Math.floor(hosts.length / SAMPLE_SIZE);
  const addresses = Array.from({ length: SAMPLE_SIZE }, (_, i) => `https://${hosts[i * step]}/login`);
  // Some are left out on purpose, because they are on very popular sites.
  expect((await stopped(addresses)).length).toBeGreaterThan(SAMPLE_SIZE * 0.95);
});
