import { expect, test } from '@playwright/test';

test('found files are grouped by where they are and what they are', async ({ page }) => {
  await page.goto('/#/scan/secrets');
  await page.getByRole('button', { name: 'Find secret files' }).click();
  const oneDrive = page.getByRole('region', { name: 'Inside your OneDrive folder, on drive C:' });
  await expect(oneDrive).toContainText('passwords.xlsx');
  await expect(oneDrive).toContainText('not while you are signed in');
  await expect(oneDrive.getByRole('link', { name: 'Make an encrypted drive' })).toHaveAttribute('href', '#/drive');
  const other = page.getByRole('region', { name: 'Not in a cloud folder Hüter knows, on drive C:' });
  await expect(other).toContainText('wallet backup.txt');
  await expect(other.getByRole('heading', { name: 'Private keys' })).toBeVisible();
  const d = page.getByRole('region', { name: 'Not in a cloud folder Hüter knows, on drive D:' });
  await expect(d).toContainText('Tax papers');
  await expect(d).toContainText("couldn't tell whether drive D: is encrypted");
  await expect(page.getByRole('main')).toContainText('5 found among 4,200 files.');
  await expect(page.getByRole('main')).toContainText("couldn't read where Dropbox keeps its files");
  await expect(page.getByRole('main')).not.toContainText(/upload|only on this PC/i);
  await other.getByRole('button', { name: 'Open its folder' }).first().click();
  await expect(other.getByRole('alert')).toContainText('can’t open folders');
});

test('the places fit a narrow window with large text', async ({ page }) => {
  await page.setViewportSize({ width: 480, height: 800 });
  await page.goto('/#/scan/secrets');
  await page.addStyleTag({ content: 'html { font-size: 32px }' });
  await page.getByRole('button', { name: 'Find secret files' }).click();
  await expect(page.getByText('Tax Return 2025.pdf')).toBeVisible();
  expect(await page.getByRole('main').evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(0);
});
