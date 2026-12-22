import { expect, test } from '@playwright/test';

test('a password is judged here, and leaks are only checked after a click', async ({ page }) => {
  await page.goto('/#/passwords');
  const box = page.getByRole('textbox', { name: 'Password' }).or(page.locator('input[type="password"]'));
  await box.first().fill('password123');
  await expect(page.getByRole('main')).not.toContainText('Found');
  await page.getByRole('button', { name: 'Check for leaks' }).click();
  await expect(page.getByRole('main')).toContainText('Found 52,256,179 times in leaks');
});

test('an app is updated only after a click, and leaves the list', async ({ page }) => {
  await page.goto('/#/clean/updates');
  const main = page.getByRole('main');
  await expect(main).toContainText('1.0 to 1.1');
  await main.getByRole('button', { name: 'Update Notes' }).click();
  await expect(main.getByRole('status').filter({ hasText: 'Updated Notes' })).toBeVisible();
  await expect(main).not.toContainText('1.0 to 1.1');
});

test('setting up shows the changes before it makes them', async ({ page }) => {
  await page.goto('/#/to-fix');
  const setup = page.getByRole('region', { name: 'Set it up for me' });
  await setup.getByRole('button', { name: 'Show the changes' }).click();
  await expect(setup.getByRole('checkbox')).toBeChecked();
  await setup.getByRole('button', { name: 'Apply these' }).click();
  await expect(setup.getByRole('status')).toContainText('Ransomware shield: done');
});

test('a protection is switched on and the button goes away', async ({ page }) => {
  await page.goto('/#/protect');
  const defender = page.getByRole('region', { name: 'Microsoft Defender' });
  const turnOn = defender.getByRole('button', { name: 'Turn on Ransomware shield' });
  await turnOn.click();
  await expect(turnOn).toHaveCount(0);
});
