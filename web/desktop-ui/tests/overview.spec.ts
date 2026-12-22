import { expect, test } from '@playwright/test';

test('shows the score and what to fix', async ({ page }) => {
  await page.goto('/');
  const today = page.getByRole('region', { name: 'Your home today' });
  await expect(today.getByRole('heading')).toHaveText('Your home is protected.');
  await expect(today).toContainText('92');
  await today.getByRole('link', { name: 'See 2 things to fix' }).click();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Things to fix');
  await expect(page.getByRole('article')).toHaveCount(2);
});

test('says so when nothing has been checked', async ({ page }) => {
  await page.goto('/?sample=empty');
  const today = page.getByRole('region', { name: 'Your home today' });
  await expect(today.getByRole('heading')).toHaveText('Nothing has been checked yet.');
  await expect(today).not.toContainText('Protected', { ignoreCase: false });
  await expect(today.getByRole('listitem').filter({ hasText: 'Not checked yet' })).toHaveCount(6);
  await expect(today.getByRole('link')).toHaveCount(0);
});

test('a check that failed is not shown as good', async ({ page }) => {
  await page.goto('/?sample=partial');
  const today = page.getByRole('region', { name: 'Your home today' });
  await expect(today.getByRole('heading')).toHaveText('Some checks are missing.');
  await expect(today).toContainText("1 check couldn't be completed.");
  await expect(today.getByRole('img', { name: "Couldn't check" })).toHaveCount(1);
});

test('puts something urgent first', async ({ page }) => {
  await page.goto('/?sample=urgent#/to-fix');
  await expect(page.getByRole('article').first()).toContainText('Real-time antivirus');
  await expect(page.getByRole('img', { name: 'Urgent' })).toHaveCount(1);
});

test('sample data is always labelled', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByRole('banner')).toContainText('Sample data');
});

test('search finds a feature and opens its screen', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('searchbox').fill('bedtime');
  await page.getByRole('link', { name: 'Bedtime schedules' }).click();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Family');
  await expect(page.getByRole('link', { name: 'Family', exact: true })).toHaveAttribute('aria-current', 'page');
});

test('the theme can be picked with the keyboard and is remembered', async ({ page }) => {
  await page.goto('/#/settings');
  const theme = page.getByRole('combobox', { name: /Theme/ });
  await theme.focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('option')).toHaveCount(3);
  await page.keyboard.press('p');
  await page.keyboard.press('Enter');
  await expect(theme).toHaveText('Paper');
  await expect(theme).toBeFocused();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'paper');
  await page.reload();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'paper');
});

test('Escape closes the menu and keeps the old choice', async ({ page }) => {
  await page.goto('/#/settings');
  const theme = page.getByRole('combobox', { name: /Theme/ });
  await theme.click();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Escape');
  await expect(theme).toHaveAttribute('aria-expanded', 'false');
  await expect(theme).toHaveText('Night');
});

test('nothing is loaded from another address', async ({ page }) => {
  const outside: string[] = [];
  page.on('request', (request) => {
    if (!request.url().startsWith('http://localhost:4173/')) outside.push(request.url());
  });
  await page.goto('/', { waitUntil: 'networkidle' });
  expect(outside).toEqual([]);
});

test('shows each area of the score with what pulls it down', async ({ page }) => {
  await page.goto('/');
  const areas = page.getByRole('region', { name: 'Your score, by area' });
  await expect(areas.getByRole('heading', { level: 3 })).toHaveCount(6);
  const updates = areas.getByRole('listitem').filter({ hasText: 'Updates' }).first();
  await expect(updates).toContainText('4 apps out of date');
  await expect(updates).toContainText('20% of the score');
  const privacy = areas.getByRole('listitem').filter({ hasText: 'Privacy and accounts' });
  await expect(privacy).toContainText("Not checked yet, so it isn't counted.");
});

test('an area that could not be read gets no number', async ({ page }) => {
  await page.goto('/?sample=partial');
  const areas = page.getByRole('region', { name: 'Your score, by area' });
  const network = areas.getByRole('listitem').filter({ hasText: 'Network' });
  await expect(network).toContainText("1 check couldn't be completed");
  await expect(network.getByRole('heading')).toContainText('–');
});
