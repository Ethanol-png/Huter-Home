import AxeBuilder from '@axe-core/playwright';
import { expect, type Page, test } from '@playwright/test';

const PAGES = ['overview', 'to-fix', 'protect', 'drive', 'router', 'router/wifi', 'router/devices', 'router/updates', 'undo', 'helper', 'settings', 'clean', 'clean/speed', 'clean/this-pc', 'passwords', 'clean/updates'];

/** Screens that show more after a click. */
const RESULTS = [
  { path: 'clean', button: 'Look for junk', shows: 'Temporary files' },
  { path: 'clean/big-files', button: 'Find big files', shows: 'GX010042.MP4' },
  { path: 'clean/duplicates', button: 'Find duplicates', shows: 'IMG_2204 (1).HEIC' },
  { path: 'clean/map', button: 'Measure folders', shows: 'Program Files' },
  { path: 'clean/apps', button: 'Remove Text Editor', shows: "Hüter can't bring the app back" },
  { path: 'clean/startup', button: null, shows: 'Teams.exe' },
  { path: 'clean/updates', button: null, shows: 'Notes' },
  { path: 'protect', button: null, shows: 'Safe DNS' },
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
    test(`the results of ${path} have no accessibility problems in ${theme}`, async ({ page: tab }) => {
      await tab.addInitScript((value) => localStorage.setItem('hu-theme', value), theme);
      await tab.goto(`/#/${path}`);
      if (button) await tab.getByRole('button', { name: button }).click();
      await expect(tab.getByText(shows).first()).toBeVisible();
      await expectNoProblems(tab);
    });
  }
}

for (const path of ['', 'protect', 'undo', 'passwords', 'to-fix', 'clean/apps', 'clean/startup', 'clean/speed', 'clean/this-pc', 'clean/updates']) {
  test(`nothing is cut off sideways in a narrow window with large text on /${path}`, async ({ page }) => {
    await page.setViewportSize({ width: 480, height: 800 });
    await page.goto(`/#/${path}`);
    await page.addStyleTag({ content: 'html { font-size: 32px }' });
    const main = page.getByRole('main');
    await expect(main).toBeVisible();
    expect(await main.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(0);
  });
}
