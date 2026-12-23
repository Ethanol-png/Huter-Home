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
