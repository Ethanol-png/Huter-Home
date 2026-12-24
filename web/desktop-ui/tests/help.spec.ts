import { expect, test } from '@playwright/test';

// These run against the made-up PC in src/modules/privacy/sample.ts.

test('a step of the hacked checklist can be ticked and cleared', async ({ page }) => {
  await page.goto('/#/help');
  await expect(page.getByRole('heading', { name: "I think I've been hacked" })).toBeVisible();
  const step = page.getByRole('checkbox', { name: /Take this PC off the internet/ });
  await step.check();
  await page.getByRole('link', { name: 'Two-step sign-in' }).click();
  await expect(page.getByRole('heading', { name: 'Turn on two-step sign-in' })).toBeVisible();
  await page.getByRole('link', { name: 'Been hacked?' }).click();
  await expect(step).toBeChecked();
  await page.getByRole('button', { name: 'Clear my ticks' }).click();
  await expect(step).not.toBeChecked();
});

test('search and the passwords screen lead to the guides', async ({ page }) => {
  await page.goto('/#/passwords');
  await page.getByRole('link', { name: 'Start a password manager' }).click();
  await expect(page.getByRole('heading', { name: 'Start a password manager' })).toBeVisible();
  await page.getByRole('link', { name: 'Overview' }).click();
  await page.getByRole('searchbox').fill('hacked');
  await page.getByRole('link', { name: /I think I've been hacked/ }).click();
  await expect(page.getByRole('heading', { name: "I think I've been hacked" })).toBeVisible();
});

test('the learn cards are shown under Help', async ({ page }) => {
  await page.goto('/#/help/learn');
  await expect(page.getByRole('heading', { name: 'What the score means' })).toBeVisible();
});
