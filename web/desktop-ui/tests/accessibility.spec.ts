import AxeBuilder from '@axe-core/playwright';
import { expect, test } from '@playwright/test';

const PAGES = ['overview', 'to-fix', 'protect', 'network', 'drive', 'undo', 'helper', 'settings'];

for (const theme of ['night', 'paper']) {
  for (const page of PAGES) {
    test(`${page} has no accessibility problems in ${theme}`, async ({ page: tab }) => {
      await tab.addInitScript((value) => localStorage.setItem('hu-theme', value), theme);
      await tab.goto(`/#/${page}`);
      await expect(tab.getByRole('heading', { level: 1 })).toBeVisible();
      const { violations } = await new AxeBuilder({ page: tab })
        .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice'])
        .analyze();
      expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.html).join(' | ')}`)).toEqual([]);
    });
  }
}

test('nothing is cut off sideways in a narrow window with large text', async ({ page }) => {
  await page.setViewportSize({ width: 480, height: 800 });
  await page.goto('/');
  await page.addStyleTag({ content: 'html { font-size: 32px }' });
  const main = page.getByRole('main');
  await expect(main).toBeVisible();
  expect(await main.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(0);
});
