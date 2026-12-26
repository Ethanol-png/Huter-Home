// The animations, for people who haven't asked for less movement. The other
// tests run with them off.
import { expect, test } from '@playwright/test';

test.use({ contextOptions: { reducedMotion: 'no-preference' } });

test('a screen arrives, comes to rest and stays usable', async ({ page }) => {
  await page.goto('/#/scan');
  await page.getByRole('link', { name: 'Overview', exact: true }).click();
  await page.getByRole('link', { name: 'Scan & remove', exact: true }).click();
  const start = page.getByRole('button', { name: 'Start the scan' });
  await expect(start).toBeVisible();
  // Nothing is left shifted or faded once the movement is over.
  await expect
    .poll(() =>
      page.evaluate(() => document.getAnimations().filter((a) => a.playState === 'running').length),
    )
    .toBe(0);
  await start.click();
  await expect(page.getByRole('heading', { name: /to look at/ })).toBeVisible();
});

test('the score counts up to the real one', async ({ page }) => {
  await page.goto('/');
  const ring = page.getByRole('region', { name: 'Your home today' });
  await expect(ring.getByText('92', { exact: true })).toBeVisible();
});

test('the radar is for the eyes only', async ({ page }) => {
  await page.goto('/#/scan');
  await page.getByRole('button', { name: 'Start the scan' }).click();
  await expect(page.locator('.stage:not([aria-hidden="true"])')).toHaveCount(0);
});
