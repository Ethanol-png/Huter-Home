import { expect, test } from '@playwright/test';

test('the Trust page shows what may be contacted, the limits and the cryptography', async ({ page }) => {
  await page.goto('/#/settings');
  await page.getByRole('link', { name: 'Trust' }).click();
  const contacts = page.getByRole('region', { name: 'What Hüter can contact, and why' });
  await expect(contacts).toContainText('api.pwnedpasswords.com');
  await expect(contacts).toContainText('not a record');
  await expect(page.getByRole('region', { name: 'Threat data for scans' })).toContainText('not signed separately');
  await expect(page.getByRole('region', { name: /protect against/ })).toContainText('Not covered yet');
  await expect(page.getByRole('region', { name: 'Cryptography' })).toContainText('XChaCha20-Poly1305');
  await expect(page.getByRole('main')).not.toContainText('](');
});

test('the support report is shown in full before it can be saved', async ({ page }) => {
  await page.goto('/#/settings/report');
  const save = page.getByRole('button', { name: 'Save it to a file' });
  await expect(save).toHaveCount(0);
  await page.getByRole('button', { name: 'Write the report' }).click();
  await expect(page.getByRole('main')).toContainText('checkup.firewall: good');
  await save.click();
  await expect(page.getByRole('alert')).toContainText('can’t save');
});
