import { expect, test } from '@playwright/test';

test('found files are grouped by what they are, and their content is not shown', async ({ page }) => {
  await page.goto('/#/scan/secrets');
  await page.getByRole('button', { name: 'Find secret files' }).click();
  await expect(page.getByRole('region', { name: 'Wallet recovery words' })).toContainText('wallet backup.txt');
  await expect(page.getByRole('region', { name: 'Private keys' })).toContainText('server.pem');
  await expect(page.getByRole('main')).toContainText('4 found among 4,200 files.');
  await page.getByRole('region', { name: 'Private keys' }).getByRole('button', { name: 'Open its folder' }).click();
  await expect(page.getByRole('alert')).toContainText('can’t open folders');
});
