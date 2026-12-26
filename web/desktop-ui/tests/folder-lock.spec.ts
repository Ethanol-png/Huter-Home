import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

// These run against the pretend folder in src/modules/drive/folder/sample.ts. The
// real commands work in crates/hu-vault/src/folder.rs, which has its own tests.

async function noProblems(page: Page) {
  const { violations } = await new AxeBuilder({ page })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice'])
    .analyze();
  expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.html).join(' | ')}`)).toEqual([]);
}

test('a folder is set up, its card kept, and only then locked', async ({ page }) => {
  await page.goto('/#/drive');
  await page.getByRole('button', { name: 'Lock a folder' }).click();
  await expect(page.getByText('The 12 files (48.6 MB)')).toBeVisible();

  await page.getByLabel('Password', { exact: true }).fill('four words make it long');
  await page.getByLabel('Password again', { exact: true }).fill('four words make it long');
  await page.getByRole('button', { name: 'Show the QR code' }).click();
  await page.getByLabel('2. Type the 6-digit code it shows').fill('123456');
  await page.getByRole('button', { name: 'Check the code' }).click();
  await noProblems(page);
  await page.getByRole('button', { name: 'Set up folder lock' }).click();

  await expect(page.getByRole('heading', { name: 'Your recovery card' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Lock the folder' })).toHaveCount(0);
  await page.getByLabel("I've stored this card somewhere safe").check();
  await page.getByRole('button', { name: 'Continue' }).click();

  await page.getByRole('button', { name: 'Lock the folder' }).click();
  await expect(page.getByRole('heading', { name: 'Papers is locked' })).toBeVisible();
  await expect(page.getByText('HUTERLOCK.exe')).toBeVisible();
  await noProblems(page);
});

test('a folder that cannot be locked whole is left alone, and says why', async ({ page }) => {
  await page.goto('/?cant-lock#/drive');
  await page.getByRole('button', { name: 'Lock a folder' }).click();
  await expect(page.getByText("can't be locked as it is")).toBeVisible();
  await expect(page.getByText('it is a link, not a file')).toBeVisible();
  await noProblems(page);
});
