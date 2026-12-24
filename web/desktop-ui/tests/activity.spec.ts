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

test('a new USB drive is scanned only after a click', async ({ page }) => {
  await page.goto('/#/scan/activity');
  const stick = page.getByRole('listitem').filter({ hasText: 'New USB drive: PHOTOS' });
  await stick.getByRole('button', { name: 'Scan it' }).click();
  await expect(page.getByRole('heading', { name: '3 files to look at' })).toBeVisible();
  await expect(page).toHaveURL(/#\/scan$/);
});

const arrive = (about: string) => [
  (offer: { about: string; title: string }) =>
    window.dispatchEvent(new CustomEvent('hu-sample-stick-arrived', { detail: offer })),
  { about, title: 'New USB drive: PHOTOS' },
] as const;

test('the offer for a new USB drive can be turned down or taken', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
  await page.evaluate(...arrive('stick:1A2B3C4D'));
  await page.getByRole('button', { name: 'Not now' }).click();
  await expect(page.getByText('New USB drive: PHOTOS')).toHaveCount(0);
  await expect(page).not.toHaveURL(/scan/);

  await page.evaluate(...arrive('stick:1A2B3C4D'));
  await page.getByRole('button', { name: 'Scan it' }).click();
  await expect(page.getByRole('heading', { name: '3 files to look at' })).toBeVisible();
});

test('a USB drive that was pulled out is not scanned', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
  await page.evaluate(...arrive('stick:00000000'));
  await page.getByRole('button', { name: 'Scan it' }).click();
  await expect(page.getByText("That USB drive isn't plugged in any more.")).toBeVisible();
  await expect(page).not.toHaveURL(/scan/);
});

test('a protection that was switched off leads to the Protect screen', async ({ page }) => {
  await page.goto('/#/scan/activity');
  const setting = page.getByRole('listitem').filter({ hasText: 'SmartScreen was on and is now off' });
  await setting.getByRole('link', { name: 'Open Protect' }).click();
  await expect(page).toHaveURL(/#\/protect/);
});
