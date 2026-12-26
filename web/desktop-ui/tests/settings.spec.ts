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

test('the health report is shown in full before it can be saved', async ({ page }) => {
  await page.goto('/#/settings/health');
  const save = page.getByRole('button', { name: 'Save it as a web page' });
  await expect(save).toHaveCount(0);
  await page.getByRole('button', { name: 'Make the health report' }).click();
  const report = page.getByRole('region', { name: 'Hüter Home health report' });
  await expect(report).toContainText('may still appear');
  await expect(report).toContainText('Backups: not checked');
  await save.click();
  await expect(page.getByRole('alert')).toContainText('can’t save');
  await expect(page.getByRole('alert')).toBeInViewport();
});

test('only the ticked data is forgotten, after a second click', async ({ page }) => {
  await page.goto('/#/settings/data');
  const forget = page.getByRole('button', { name: 'Forget what is ticked' });
  await expect(forget).toBeDisabled();
  const backups = page.getByRole('checkbox', { name: 'Which folders to back up' });
  await expect(backups).not.toBeChecked();
  await page.getByRole('checkbox', { name: 'The home network' }).check();
  await forget.click();
  const ask = page.getByRole('group', { name: 'Forget what is ticked' });
  await expect(ask).toContainText('can’t be undone');
  await expect(ask).toContainText('look new again');
  await expect(ask).not.toContainText('last backup');
  await ask.getByRole('button', { name: 'Keep it' }).click();
  await backups.check();
  await forget.click();
  await expect(ask).toContainText('not the backups');
  await ask.getByRole('button', { name: 'Forget it' }).click();
  await expect(page.getByRole('status')).toContainText('Forgotten.');
  await expect(page.getByRole('listitem').filter({ hasText: 'The home network' })).toContainText('Nothing kept');
  await expect(page.getByRole('listitem').filter({ hasText: 'The activity timeline' })).toContainText('2 files');
});

test('the data page says what stays, and that a copy is not redacted', async ({ page }) => {
  await page.goto('/#/settings/data');
  await expect(page.getByRole('region', { name: 'Always kept' })).toContainText('Quarantine');
  await expect(page.getByRole('main')).toContainText('not redacted');
  await page.getByRole('button', { name: 'Save a copy of all of it' }).click();
  await expect(page.getByRole('alert')).toContainText('can’t save a copy');
});

test('a new version is looked for on a click, and installed only after another', async ({ page }) => {
  await page.goto('/?update#/settings');
  const updates = page.getByRole('region', { name: 'Updates' });
  await expect(updates).not.toContainText('is ready');
  await expect(updates.getByRole('checkbox')).not.toBeChecked();
  await updates.getByRole('button', { name: 'Check for a new version' }).click();
  await expect(updates).toContainText('Version 0.2.0 is ready, a download of 45 MB');
  await updates.getByRole('button', { name: 'Download and install' }).click();
  await expect(updates.getByRole('alert')).toContainText('nothing to install');
});

test('the overview mentions a new version only if looking was switched on', async ({ page }) => {
  await page.goto('/?update#/overview');
  await expect(page.getByRole('main')).not.toContainText('is ready');
  await page.goto('/?update#/settings');
  await page.getByRole('checkbox', { name: /when Hüter opens/ }).check();
  await page.goto('/?update#/overview');
  await page.reload();
  await expect(page.getByRole('main')).toContainText('Hüter 0.2.0 is ready');
});
