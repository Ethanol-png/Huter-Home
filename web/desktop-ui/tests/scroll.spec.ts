// Only the page and the side bar scroll. If the window itself can, the title bar
// and the side bar slide out of sight and the app looks broken.
import { expect, type Page, test } from '@playwright/test';

test.use({ viewport: { width: 1100, height: 700 } });

const SCREENS = [
  '',
  'to-fix',
  'scan',
  'scan/activity',
  'clean',
  'clean/apps',
  'clean/startup',
  'protect',
  'privacy',
  'network',
  'router',
  'drive',
  'help',
  'settings',
];

/** How far the window has been, or could be, scrolled. */
const loose = (page: Page) =>
  page.evaluate(() => {
    const root = document.documentElement;
    document.querySelector('main')?.lastElementChild?.scrollIntoView(false);
    return { more: root.scrollHeight - innerHeight, moved: root.scrollTop + document.body.scrollTop };
  });

for (const screen of SCREENS) {
  test(`the window never scrolls on #/${screen}`, async ({ page }) => {
    await page.goto(`/#/${screen}`);
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
    await page.mouse.move(700, 400);
    await page.mouse.wheel(0, 20000);
    await expect.poll(() => loose(page)).toEqual({ more: 0, moved: 0 });
    await expect(page.getByRole('banner')).toBeInViewport({ ratio: 1 });
  });
}
