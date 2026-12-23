import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

// These run against the pretend backups in src/modules/drive/backup/sample.ts.
// The real commands are tested in apps/desktop/tests/backup.rs and
// crates/hu-backup.

async function noProblems(page: Page) {
  const { violations } = await new AxeBuilder({ page })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice'])
    .analyze();
  expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.html).join(' | ')}`)).toEqual([]);
}

async function open(page: Page, query = '') {
  await page.goto(`/?${query}#/drive`);
  await page.getByRole('button', { name: 'Open the backup Family PC' }).click();
  await page.getByLabel('Password', { exact: true }).fill('sample password');
  await page.getByLabel('6-digit code from your authenticator app').fill('123456');
  await page.getByRole('button', { name: 'Open the backup' }).click();
  await expect(page.getByRole('heading', { name: 'Family PC' })).toBeVisible();
}

test('a backup is set up with the same encryption menus', async ({ page }) => {
  await page.goto('/#/drive');
  await expect(page.getByText('Last backup:')).toBeVisible();
  await page.getByRole('button', { name: 'Set up a backup on HOLIDAY' }).click();
  await page.getByRole('combobox', { name: 'Encryption type' }).click();
  await expect(page.getByRole('option')).toHaveCount(4);
  await page.getByRole('option', { name: 'Password Simplest' }).click();
  await page.getByRole('combobox', { name: 'Cipher' }).click();
  await expect(page.getByRole('option')).toHaveCount(3);
  await page.keyboard.press('Escape');
  await expect(page.getByText('"Huter Backup" is added')).toBeVisible();
  await page.getByRole('textbox', { name: 'Password', exact: true }).fill('four words make it long');
  await page.getByLabel('Password again', { exact: true }).fill('four words make it long');
  await page.getByRole('button', { name: 'Make the encrypted backup' }).click();

  await expect(page.getByText('Opens the backup on its own')).toBeVisible();
  await page.getByLabel("I've stored this card somewhere safe").check();
  await page.getByRole('button', { name: 'Continue' }).click();
  await expect(page.getByText('There is no version yet.')).toBeVisible();
  await noProblems(page);
  await page.getByRole('button', { name: 'Back up now' }).click();
  await expect(page.getByText('Hüter read one file back, and it matched.')).toBeVisible();
  await expect(page.getByRole('button', { name: /^Look inside and restore from/ })).toHaveCount(1);
});

test('a version can be looked into and restored from', async ({ page }) => {
  await open(page);
  await page.getByRole('button', { name: /^Look inside and restore from/ }).first().click();
  await page.getByRole('button', { name: 'Documents', exact: true }).click();
  await expect(page.getByText('Budget.xlsx')).toBeVisible();
  await noProblems(page);
  await page.getByRole('button', { name: 'Restore Budget.xlsx' }).click();
  // Said where the person is looking, not at the top of a long screen.
  await expect(page.getByText('1 file restored to')).toBeInViewport();
  await page.getByRole('button', { name: 'All folders' }).click();
  await page.getByRole('button', { name: 'Restore everything' }).click();
  await expect(page.getByText('9,722 files restored to')).toBeVisible();
  await page.getByRole('button', { name: 'Check this version' }).click();
  await expect(page.getByText('Nothing is damaged.')).toBeVisible();
});

test('removing a version takes a second click', async ({ page }) => {
  await open(page);
  const versions = page.getByRole('button', { name: /^Look inside and restore from/ });
  await expect(versions).toHaveCount(2);
  await page.getByRole('button', { name: /^Remove the version from/ }).first().click();
  await page.getByRole('button', { name: 'Keep it' }).click();
  await expect(versions).toHaveCount(2);
  await page.getByRole('button', { name: /^Remove the version from/ }).first().click();
  await page.getByRole('button', { name: 'Remove for good' }).click();
  await expect(versions).toHaveCount(1);
});

test('a backup carries on while another screen is open, and can be stopped', async ({ page }) => {
  await open(page, 'slow');
  await page.getByRole('button', { name: 'Back up now' }).click();
  await expect(page.getByRole('progressbar')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Lock the backup' })).toBeDisabled();
  await noProblems(page);
  await page.evaluate(() => (location.hash = '#/'));
  await expect(page.getByRole('progressbar')).toHaveCount(0);
  await page.evaluate(() => (location.hash = '#/drive'));
  await expect(page.getByRole('progressbar')).toBeVisible();
  await page.getByRole('button', { name: 'Stop', exact: true }).click();
  await expect(page.getByText('the next backup continues from there')).toBeVisible();
});

test('files that were left out, damage and a full drive are said plainly', async ({ page }) => {
  await open(page, 'skipped');
  await page.getByRole('button', { name: 'Back up now' }).click();
  await expect(page.getByRole('alert')).toContainText('Mail.pst: another program is using it');

  await open(page, 'worn');
  await page.getByRole('button', { name: 'Back up now' }).click();
  await expect(page.getByRole('alert')).toContainText('came back damaged');

  await open(page, 'full');
  await page.getByRole('button', { name: 'Back up now' }).click();
  await expect(page.getByRole('alert')).toContainText('Remove an old version to make room');
});

test('folders can be added and taken off the list', async ({ page }) => {
  await open(page);
  await page.getByRole('button', { name: 'Add a folder' }).click();
  await expect(page.getByText('C:\\Users\\Sample\\Videos')).toBeVisible();
  for (const name of ['Documents', 'Pictures', 'Videos']) {
    await page.getByRole('button', { name: `Don't back up ${name}` }).click();
  }
  await expect(page.getByText('No folder is picked yet.')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Back up now' })).toBeDisabled();
});

test('an open backup fits a narrow window with large text', async ({ page }) => {
  await page.setViewportSize({ width: 480, height: 800 });
  await open(page);
  await page.addStyleTag({ content: 'html { font-size: 32px }' });
  await page.getByRole('button', { name: /^Look inside and restore from/ }).first().click();
  await expect(page.getByRole('button', { name: 'Documents', exact: true })).toBeVisible();
  const main = page.getByRole('main');
  expect(await main.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(0);
});
