import { expect, type Page, test } from '@playwright/test';

async function scan(page: Page) {
  await page.goto('/#/scan');
  await page.getByRole('button', { name: 'Start the scan' }).click();
  await expect(page.getByRole('heading', { name: '3 files to look at' })).toBeVisible();
}

test('doubtful and merely unwanted files are not ticked', async ({ page }) => {
  await scan(page);
  await expect(page.getByRole('checkbox', { name: 'invoice.pdf.exe' })).toBeChecked();
  await expect(page.getByRole('checkbox', { name: 'free-video-converter-setup.exe' })).not.toBeChecked();
  const doubtful = page.getByRole('listitem').filter({ hasText: 'old-game-patch.dll' });
  await expect(doubtful.getByRole('checkbox')).not.toBeChecked();
  await expect(doubtful).toContainText('Probably a mistake.');
  await expect(page.getByRole('group', { name: 'Your choice' })).toContainText('1 file, 208 KB');
});

test('files go to quarantine by a click and can be brought back', async ({ page }) => {
  await scan(page);
  await page.getByRole('button', { name: 'Move to quarantine' }).click();
  await expect(page.getByText('1 file moved to quarantine.')).toBeVisible();
  await expect(page.getByRole('checkbox', { name: 'invoice.pdf.exe' })).toHaveCount(0);

  await page.getByRole('link', { name: 'Quarantine', exact: true }).click();
  const item = page.getByRole('listitem').filter({ hasText: 'invoice.pdf.exe' });
  await item.getByRole('button', { name: 'Put it back' }).click();
  await expect(item).toContainText('Only do this if you are sure');
  await item.getByRole('button', { name: 'Put it back' }).click();
  await expect(page.getByText('invoice.pdf.exe is back in')).toBeVisible();
  await expect(item).toHaveCount(0);
});

test('a newer file in the old place is never replaced', async ({ page }) => {
  await page.goto('/#/scan/quarantine');
  const item = page.getByRole('listitem').filter({ hasText: 'eicar.com' });
  await item.getByRole('button', { name: 'Put it back' }).click();
  await item.getByRole('button', { name: 'Put it back' }).click();
  await expect(page.getByText('A newer file is in its old place')).toBeVisible();
  await item.getByRole('button', { name: 'Put it next to the newer file' }).click();
  await expect(item).toHaveCount(0);
});

test('deleting from quarantine takes a second click', async ({ page }) => {
  await page.goto('/#/scan/quarantine');
  const item = page.getByRole('listitem').filter({ hasText: 'eicar.com' });
  await item.getByRole('button', { name: 'Delete it' }).click();
  await item.getByRole('button', { name: 'Leave it here' }).click();
  await expect(item).toBeVisible();
  await item.getByRole('button', { name: 'Delete it' }).click();
  await item.getByRole('button', { name: 'Delete for good' }).click();
  await expect(page.getByText('Nothing is in quarantine.')).toBeVisible();
});

test('a second opinion and a file that is fine', async ({ page }) => {
  await scan(page);
  const file = page.getByRole('listitem').filter({ hasText: 'free-video-converter-setup.exe' });
  await file.getByRole('button', { name: 'Ask Defender too' }).click();
  await expect(file).toContainText('Microsoft Defender found nothing in it.');
  await file.getByRole('button', { name: 'This file is fine' }).click();
  await expect(file).toHaveCount(0);
  await expect(page.getByRole('heading', { name: '2 files to look at' })).toBeVisible();
});

test('a stopped scan never says that the PC is clean', async ({ page }) => {
  await page.goto('/#/scan');
  await page.getByRole('combobox', { name: 'What to scan' }).click();
  await page.getByRole('option', { name: 'Drive D:' }).click();
  await page.getByRole('button', { name: 'Start the scan' }).click();
  await page.getByRole('button', { name: 'Stop' }).click();
  await expect(page.getByRole('heading', { name: 'Nothing found before you stopped' })).toBeVisible();
  await expect(page.getByRole('main')).not.toContainText('Nothing harmful found');
});

test('what the right-click menu asked for is scanned at once, and only once', async ({ page }) => {
  await page.addInitScript(() => {
    if (!sessionStorage.getItem('hu-sample-asked-before')) {
      sessionStorage.setItem('hu-sample-asked', 'C:\\Users\\sam\\Downloads');
      sessionStorage.setItem('hu-sample-asked-before', 'yes');
    }
  });
  await page.goto('/');
  await expect(page.getByRole('heading', { name: '3 files to look at' })).toBeVisible();
  await expect(page).toHaveURL(/#\/scan$/);

  await page.reload();
  await expect(page.getByRole('button', { name: 'Start the scan' })).toBeVisible();
});

test('files held over the window are offered a scan, and a drop starts it', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
  const over = (detail: boolean) =>
    page.evaluate((value) => window.dispatchEvent(new CustomEvent('hu-sample-drop-over', { detail: value })), detail);
  await over(true);
  await expect(page.getByText('Drop to scan')).toBeVisible();
  await over(false);
  await expect(page.getByText('Drop to scan')).toHaveCount(0);

  await page.evaluate(() => {
    sessionStorage.setItem('hu-sample-asked', 'dropped');
    sessionStorage.setItem('hu-sample-skipped', '2');
    window.dispatchEvent(new CustomEvent('hu-sample-scan-asked'));
  });
  await expect(page.getByRole('heading', { name: '3 files to look at' })).toBeVisible();
  await expect(page.getByText('2 items were left out of this scan.')).toBeVisible();
  await expect(page).toHaveURL(/#\/scan$/);
});

test('a drop with nothing that can be scanned says so', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
  await page.evaluate(() => {
    sessionStorage.setItem('hu-sample-asked', '');
    sessionStorage.setItem('hu-sample-skipped', '1');
    window.dispatchEvent(new CustomEvent('hu-sample-scan-asked'));
  });
  await expect(page.getByText('Nothing was scanned. 1 item was left out')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Start the scan' })).toBeVisible();
});

test('a picked file is opened in the sandbox, also in a narrow window with large text', async ({ page }) => {
  await page.setViewportSize({ width: 480, height: 800 });
  await page.goto('/#/scan');
  await page.addStyleTag({ content: 'html { font-size: 32px }' });
  const card = page.getByRole('region', { name: 'Open a file in Windows Sandbox' });
  await expect(card.getByRole('button', { name: 'Open in Windows Sandbox' })).toHaveCount(0);
  await card.getByRole('button', { name: 'Pick a file' }).click();
  await expect(card).toContainText('free-video-converter-setup.exe');
  await card.getByRole('button', { name: 'Open in Windows Sandbox' }).click();
  await expect(card.getByRole('status')).toContainText('asked Windows to open the sandbox');
  await expect(card).toContainText("doesn't show that the file is safe");
  expect(await page.getByRole('main').evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(0);
});
