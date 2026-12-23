import { expect, test } from '@playwright/test';

test('what happened is listed, and watching can be switched off', async ({ page }) => {
  await page.goto('/#/scan/activity');
  const events = page.getByRole('list', { name: 'What happened' });
  await expect(events).toContainText('AnyDesk can let someone else control this PC');
  await expect(page.getByRole('heading', { name: 'Watching' })).toBeVisible();
  await page.getByRole('button', { name: 'Stop watching' }).click();
  await expect(page.getByRole('heading', { name: 'Not watching' })).toBeVisible();
});

test('a person can ask not to be told again, and take that back', async ({ page }) => {
  await page.goto('/#/scan/activity');
  const tool = page.getByRole('listitem').filter({ hasText: 'AnyDesk' });
  await tool.getByRole('button', { name: "Don't tell me about this again" }).click();
  await expect(page.getByText("Hüter won't interrupt you about this again.")).toBeVisible();
  await page.getByRole('button', { name: 'Tell me about everything again' }).click();
  await expect(page.getByRole('button', { name: 'Tell me about everything again' })).toHaveCount(0);
});

test('quiet events have no buttons, and emptying the list takes a second click', async ({ page }) => {
  await page.goto('/#/scan/activity');
  await expect(page.getByRole('listitem').filter({ hasText: 'Music' }).getByRole('button')).toHaveCount(0);
  await page.getByRole('button', { name: 'Empty this list' }).click();
  await page.getByRole('button', { name: 'Empty it' }).click();
  await expect(page.getByText('Nothing has happened since Hüter started watching.')).toBeVisible();
});

test('starting with Windows is off until the person switches it on', async ({ page }) => {
  await page.goto('/#/scan/activity');
  await expect(page.getByText('Off. Hüter only runs')).toBeVisible();
  await page.getByRole('button', { name: 'Start Hüter with Windows' }).click();
  await expect(page.getByText('waits by the clock')).toBeVisible();
  await page.getByRole('button', { name: "Don't start with Windows" }).click();
  await expect(page.getByText('Off. Hüter only runs')).toBeVisible();
});
