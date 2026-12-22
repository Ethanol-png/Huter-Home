import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

// These run against the made-up PC in src/modules/privacy/sample.ts. The real
// work is tested in crates/hu-checkup, crates/hu-photo and apps/desktop.

async function noProblems(page: Page) {
  const { violations } = await new AxeBuilder({ page })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice'])
    .analyze();
  expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.html).join(' | ')}`)).toEqual([]);
}

const PARTS = [
  { path: 'privacy', shows: 'Advertising ID' },
  { path: 'privacy/apps', shows: 'meetings.exe' },
  { path: 'privacy/photos', shows: 'Choose pictures' },
  { path: 'privacy/opt-out', shows: 'Get your details out of circulation' },
  { path: 'privacy/leaks', shows: 'A card or bank account' },
];

for (const theme of ['night', 'paper']) {
  for (const { path, shows } of PARTS) {
    test(`${path} has no accessibility problems in ${theme}`, async ({ page }) => {
      await page.addInitScript((value) => localStorage.setItem('hu-theme', value), theme);
      await page.goto(`/#/${path}`);
      await expect(page.getByRole('main').getByText(shows).first()).toBeVisible();
      await noProblems(page);
    });
  }
}

for (const { path, shows } of PARTS) {
  test(`nothing is cut off sideways in a narrow window with large text on /${path}`, async ({ page }) => {
    await page.setViewportSize({ width: 480, height: 800 });
    await page.goto(`/#/${path}`);
    await page.addStyleTag({ content: 'html { font-size: 32px }' });
    const main = page.getByRole('main');
    await expect(main.getByText(shows).first()).toBeVisible();
    expect(await main.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(0);
  });
}

test('pictures are listed first, and only a second click saves copies', async ({ page }) => {
  await page.goto('/#/privacy/photos');
  await page.getByRole('button', { name: 'Choose pictures' }).click();
  await expect(page.getByText('Where it was taken')).toBeVisible();
  await expect(page.getByText('No details found')).toBeVisible();
  await expect(page.getByText('Nothing was changed.')).toBeVisible();
  await noProblems(page);
  await page.getByRole('button', { name: 'Save cleaned copies' }).click();
  await expect(page.getByRole('heading', { name: '2 copies saved' })).toBeVisible();
  await expect(page.getByText('Your originals still have their details')).toBeVisible();
});

test('a tick stays while you look elsewhere, and can be cleared', async ({ page }) => {
  await page.goto('/#/privacy/leaks');
  const step = page.getByRole('checkbox', { name: /Call your bank/ });
  await step.check();
  await page.getByRole('link', { name: 'Settings', exact: true }).last().click();
  await page.getByRole('link', { name: 'If your details leak' }).click();
  await expect(step).toBeChecked();
  await page.getByRole('button', { name: 'Clear my ticks' }).click();
  await expect(step).not.toBeChecked();
});
