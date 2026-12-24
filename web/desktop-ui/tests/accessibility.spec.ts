import AxeBuilder from '@axe-core/playwright';
import { expect, type Page, test } from '@playwright/test';

const PAGES = ['overview', 'to-fix', 'protect', 'network', 'drive', 'router', 'router/wifi', 'router/devices', 'router/updates', 'family', 'undo', 'helper', 'settings', 'settings/trust', 'settings/health', 'settings/report', 'settings/data', 'clean', 'clean/junk', 'clean/speed', 'clean/this-pc', 'passwords', 'clean/updates', 'scan', 'scan/quarantine', 'scan/activity', 'scan/secrets', 'help', 'help/accounts', 'help/password-manager', 'help/two-factor', 'help/ad-blocker', 'help/phone-dns', 'help/learn'];

/** Screens that show more after a click. */
const RESULTS = [
  { path: 'clean', button: 'Start deep scan', shows: 'Deletions and cleanup' },
  { path: 'clean/junk', button: 'Look for junk', shows: 'Temporary files' },
  { path: 'clean/big-files', button: 'Find big files', shows: 'GX010042.MP4' },
  { path: 'clean/duplicates', button: 'Find duplicates', shows: 'IMG_2204 (1).HEIC' },
  { path: 'clean/map', button: 'Measure folders', shows: 'Program Files' },
  { path: 'clean/apps', button: 'Remove Text Editor', shows: "Hüter can't bring the app back" },
  { path: 'clean/apps', button: 'Look', shows: 'OldRecorder' },
  { path: 'scan', button: 'Start the scan', shows: 'invoice.pdf.exe' },
  { path: 'scan', button: 'Pick a file', shows: 'free-video-converter-setup.exe' },
  { path: 'scan/secrets', button: 'Find secret files', shows: 'wallet backup.txt' },
  { path: 'clean/startup', button: null, shows: 'Teams.exe' },
  { path: 'clean/updates', button: null, shows: 'Notes' },
  // The last two names are from lists that load on their own.
  { path: 'protect', button: null, shows: ['Safe DNS', 'Coupon Finder', 'Example Web Filter Root'] },
  { path: 'settings/data', button: null, shows: 'Which folders to back up' },
  { path: 'settings/report', button: 'Write the report', shows: 'This is all of it' },
  { path: 'settings/health', button: 'Make the health report', shows: 'Last scan and backup' },
];

async function expectNoProblems(tab: Page) {
  const { violations } = await new AxeBuilder({ page: tab })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice'])
    .analyze();
  expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.html).join(' | ')}`)).toEqual([]);
}

for (const theme of ['night', 'paper']) {
  for (const page of PAGES) {
    test(`${page} has no accessibility problems in ${theme}`, async ({ page: tab }) => {
      await tab.addInitScript((value) => localStorage.setItem('hu-theme', value), theme);
      await tab.goto(`/#/${page}`);
      await expect(tab.getByRole('heading', { level: 1 })).toBeVisible();
      await expectNoProblems(tab);
    });
  }

  for (const { path, button, shows } of RESULTS) {
    test(`the results of ${path} have no accessibility problems in ${theme}${button ? ` after ${button}` : ''}`, async ({ page: tab }) => {
      await tab.addInitScript((value) => localStorage.setItem('hu-theme', value), theme);
      await tab.goto(`/#/${path}`);
      if (button) await tab.getByRole('button', { name: button, exact: true }).click();
      for (const text of [shows].flat()) await expect(tab.getByText(text).first()).toBeVisible();
      await expectNoProblems(tab);
    });
  }

  test(`the offer to scan a drop has no accessibility problems in ${theme}`, async ({ page: tab }) => {
    await tab.addInitScript((value) => localStorage.setItem('hu-theme', value), theme);
    await tab.goto('/');
    await expect(tab.getByRole('heading', { level: 1 })).toBeVisible();
    await tab.evaluate(() => window.dispatchEvent(new CustomEvent('hu-sample-drop-over', { detail: true })));
    await expect(tab.getByText('Drop to scan')).toBeVisible();
    await expectNoProblems(tab);
  });

  test(`the offer to scan a USB drive has no accessibility problems in ${theme}`, async ({ page: tab }) => {
    await tab.addInitScript((value) => localStorage.setItem('hu-theme', value), theme);
    await tab.goto('/');
    await expect(tab.getByRole('heading', { level: 1 })).toBeVisible();
    await tab.evaluate(() =>
      window.dispatchEvent(
        new CustomEvent('hu-sample-stick-arrived', { detail: { about: 'stick:1A2B3C4D', title: 'New USB drive: PHOTOS' } }),
      ),
    );
    await expect(tab.getByRole('button', { name: 'Not now' })).toBeVisible();
    await expectNoProblems(tab);
  });

  test(`the report of a Deep Clean has no accessibility problems in ${theme}`, async ({ page: tab }) => {
    await tab.addInitScript((value) => localStorage.setItem('hu-theme', value), theme);
    await tab.goto('/#/clean');
    await tab.getByRole('button', { name: 'Start deep scan' }).click();
    await tab.getByRole('button', { name: 'Apply selected' }).click();
    await expect(tab.getByRole('button', { name: 'Undo all' })).toBeVisible();
    await expectNoProblems(tab);
  });
}

test('the large text of a narrow window does not cut off a health report', async ({ page }) => {
  await page.setViewportSize({ width: 480, height: 800 });
  await page.goto('/#/settings/health');
  await page.addStyleTag({ content: 'html { font-size: 32px }' });
  await page.getByRole('button', { name: 'Make the health report' }).click();
  await expect(page.getByRole('button', { name: 'Save it as a web page' })).toBeVisible();
  expect(await page.getByRole('main').evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(0);
});

test('the large text of a narrow window does not cut off a Deep Clean review', async ({ page }) => {
  await page.setViewportSize({ width: 480, height: 800 });
  await page.goto('/#/clean');
  await page.addStyleTag({ content: 'html { font-size: 32px }' });
  await page.getByRole('button', { name: 'Start deep scan' }).click();
  await expect(page.getByRole('button', { name: 'Apply selected' })).toBeVisible();
  expect(await page.getByRole('main').evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(0);
});

for (const path of ['', 'protect', 'undo', 'passwords', 'to-fix', 'clean', 'clean/junk', 'clean/apps', 'clean/startup', 'clean/speed', 'clean/this-pc', 'clean/updates', 'scan', 'scan/quarantine', 'scan/activity', 'scan/secrets', 'help', 'help/phone-dns', 'help/learn', 'settings', 'settings/trust', 'settings/health', 'settings/report']) {
  test(`nothing is cut off sideways in a narrow window with large text on /${path}`, async ({ page }) => {
    await page.setViewportSize({ width: 480, height: 800 });
    await page.goto(`/#/${path}`);
    await page.addStyleTag({ content: 'html { font-size: 32px }' });
    const main = page.getByRole('main');
    await expect(main).toBeVisible();
    expect(await main.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(0);
  });
}
