import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

// These run against the pretend shredder in src/modules/drive/shred/sample.ts.
// The real one is tested in crates/hu-shred and apps/desktop/tests/shred.rs.

async function noProblems(page: Page) {
  const { violations } = await new AxeBuilder({ page })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice'])
    .analyze();
  expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.html).join(' | ')}`)).toEqual([]);
}

test('files are listed first, and only a second click shreds them', async ({ page }) => {
  await page.goto('/#/drive');
  await page.getByRole('button', { name: 'Pick a folder to shred' }).click();
  await expect(page.getByRole('heading', { name: '214 files, 84.0 MB' })).toBeVisible();
  await expect(page.getByText('And 206 more')).toBeVisible();
  await expect(page.getByText("Huter Drive: it's an encrypted drive or backup")).toBeVisible();
  await expect(page.getByText("This can't be undone")).toBeVisible();
  await noProblems(page);
  await page.getByRole('button', { name: 'Keep them' }).click();
  await expect(page.getByText("This can't be undone")).toHaveCount(0);

  await page.getByRole('button', { name: 'Pick a folder to shred' }).click();
  await page.getByRole('button', { name: 'Shred 214 files for good' }).click();
  await expect(page.getByText('214 files overwritten and deleted.')).toBeVisible();
});

test('it never promises more than the drive can do', async ({ page }) => {
  await page.goto('/#/drive');
  await page.getByRole('button', { name: 'Pick files to shred' }).click();
  await expect(page.getByText("can't be guaranteed here")).toBeVisible();
  await page.goto('/?hard-disk#/drive');
  await page.getByRole('button', { name: 'Pick files to shred' }).click();
  await expect(page.getByText('overwriting once is enough')).toBeVisible();
  await expect(page.getByText("can't be guaranteed here")).toHaveCount(0);
});

test('it can be stopped', async ({ page }) => {
  await page.goto('/#/drive');
  await page.getByRole('button', { name: 'Pick a folder to shred' }).click();
  await page.getByRole('button', { name: 'Shred 214 files for good' }).click();
  await page.getByRole('button', { name: 'Stop', exact: true }).click();
  await expect(page.getByText('The rest is untouched.')).toBeVisible();
});
