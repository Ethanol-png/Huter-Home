import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

async function noProblems(page: Page) {
  const { violations } = await new AxeBuilder({ page })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice'])
    .analyze();
  expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.html).join(' | ')}`)).toEqual([]);
}

test('kinds of sites are blocked for one person, on the devices chosen', async ({ page }) => {
  await page.goto('/#/family');
  const save = page.getByRole('button', { name: 'Save to the router' });
  await expect(save).toBeDisabled();
  await page.getByRole('button', { name: 'Add a person' }).click();
  await expect(save).toBeDisabled(); // no name yet
  await page.getByLabel('Name', { exact: true }).fill('Kid');
  await page.getByLabel('Social networks').check();
  await page.getByLabel('Family tablet').check();
  await noProblems(page);
  await save.click();
  await expect(page.getByText('Blocking is on.')).toBeVisible();
  await expect(save).toBeDisabled();

  // A second person can't have the same device.
  await page.getByRole('button', { name: 'Add a person' }).click();
  await expect(page.getByLabel('Family tablet').nth(1)).toBeDisabled();
});

test('without a router it says what it needs', async ({ page }) => {
  await page.goto('/?router=none#/family');
  await expect(page.getByRole('link', { name: 'Go to Router' })).toBeVisible();
  await noProblems(page);
});
