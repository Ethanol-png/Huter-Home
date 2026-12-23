import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

// These run against the pretend drive in src/modules/drive/sample.ts. The real
// commands are tested in apps/desktop/tests/drive.rs and crates/hu-vault.

const type = (page: Page) => page.getByRole('combobox', { name: 'Encryption type' });

async function pick(page: Page, menu: string, option: string) {
  await page.getByRole('combobox', { name: menu }).click();
  await page.getByRole('option', { name: option }).click();
}

async function noProblems(page: Page) {
  const { violations } = await new AxeBuilder({ page })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice'])
    .analyze();
  expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.html).join(' | ')}`)).toEqual([]);
}

async function unlock(page: Page) {
  await page.goto('/#/drive');
  await page.getByRole('button', { name: 'Open Family papers' }).click();
  await page.getByLabel('Password', { exact: true }).fill('sample password');
  await page.getByLabel('6-digit code from your authenticator app').fill('123456');
  await page.getByRole('button', { name: 'Open the drive' }).click();
  await expect(page.getByRole('heading', { name: 'Family papers' })).toBeVisible();
}

test.describe('making a drive', () => {
  test.beforeEach(async ({ page }) => {
    await page.goto('/#/drive');
    await page.getByRole('button', { name: 'Add an encrypted drive to HOLIDAY' }).click();
  });

  test('both menus offer every choice and say where each one ends', async ({ page }) => {
    await type(page).click();
    await expect(page.getByRole('option')).toHaveCount(4);
    await page.keyboard.press('Escape');
    for (const option of ['Password Simplest', 'Post-quantum key A key', 'Post-quantum key + Google']) {
      await pick(page, 'Encryption type', option);
      await expect(page.getByText('What it protects against')).toBeVisible();
      await expect(page.getByText('Good to know')).toBeVisible();
    }
    await page.getByRole('combobox', { name: 'Cipher' }).click();
    await expect(page.getByRole('option')).toHaveCount(3);
  });

  test('a password and an authenticator are both needed for the recommended type', async ({ page }) => {
    const make = page.getByRole('button', { name: 'Make the encrypted drive' });
    await expect(type(page)).toHaveText('Password + Google Authenticator');
    await expect(page.getByText('Nothing on it is erased')).toBeVisible();
    await expect(page.getByText("Files over 4.3 GB don't fit")).toBeVisible();

    await page.getByLabel('Password', { exact: true }).fill('short');
    await expect(page.getByText('Too easy to guess.')).toBeVisible();
    await page.getByLabel('Password', { exact: true }).fill('four words make it long');
    await page.getByLabel('Password again', { exact: true }).fill('four words make it lon');
    await expect(page.getByRole('alert')).toContainText("don't match");
    await page.getByLabel('Password again', { exact: true }).fill('four words make it long');
    await expect(make).toBeDisabled();

    await page.getByRole('button', { name: 'Show the QR code' }).click();
    await expect(page.getByRole('img', { name: 'QR code' })).toBeVisible();
    await page.getByLabel('2. Type the 6-digit code it shows').fill('000000');
    await page.getByRole('button', { name: 'Check the code' }).click();
    await expect(page.getByRole('alert')).toContainText("isn't right");
    await noProblems(page);
    await expect(make).toBeDisabled();
    await page.getByLabel('2. Type the 6-digit code it shows').fill('123 456');
    await page.getByRole('button', { name: 'Check the code' }).click();
    await make.click();

    await expect(page.getByRole('heading', { name: 'Your recovery card' })).toBeVisible();
    await expect(page.getByText('Setup key', { exact: true })).toBeVisible();
    await noProblems(page);
    const next = page.getByRole('button', { name: 'Continue' });
    await expect(next).toBeDisabled();
    await page.getByLabel("I've stored this card somewhere safe").check();
    await next.click();
    await expect(page.getByRole('heading', { name: 'HOLIDAY' })).toBeVisible();
    await expect(page.getByText('Nothing here yet.')).toBeVisible();
  });

  test('a post-quantum drive needs a key file and no password', async ({ page }) => {
    await pick(page, 'Encryption type', 'Post-quantum key A key');
    await expect(page.getByLabel('Password', { exact: true })).toHaveCount(0);
    const make = page.getByRole('button', { name: 'Make the encrypted drive' });
    await expect(make).toBeDisabled();
    await page.getByLabel('Passphrase for the key file', { exact: true }).fill('four words make it long');
    await page.getByLabel('Passphrase for the key file again', { exact: true }).fill('four words make it long');
    await page.getByRole('button', { name: 'Make the key file' }).click();
    await expect(page.getByText('The key file is saved at')).toBeVisible();
    await noProblems(page);
    await make.click();
    await expect(page.getByText('Recovery code', { exact: true })).toBeVisible();
    await expect(page.getByText('Setup key', { exact: true })).toHaveCount(0);
  });
});

test.describe('opening a drive', () => {
  test('a wrong password says so and keeps the drive shut', async ({ page }) => {
    await page.goto('/#/drive');
    await page.getByRole('button', { name: 'Open Family papers' }).click();
    await page.getByLabel('Password', { exact: true }).fill('nope');
    await page.getByRole('button', { name: 'Open the drive' }).click();
    await expect(page.getByRole('alert')).toContainText("doesn't open this drive");
    await noProblems(page);
  });

  test('a new PC asks for the setup key and says why', async ({ page }) => {
    await page.goto('/?new-pc#/drive');
    await page.getByRole('button', { name: 'Open Family papers' }).click();
    await expect(page.getByLabel('Setup key')).toBeVisible();
    await expect(page.getByLabel('6-digit code from your authenticator app')).toHaveCount(0);
    await expect(page.getByText("hasn't opened the drive before")).toBeVisible();
    await noProblems(page);
  });

  test('the recovery code works alone', async ({ page }) => {
    await page.goto('/#/drive');
    await page.getByRole('button', { name: 'Open Family papers' }).click();
    await page.getByRole('button', { name: 'Use the recovery code instead' }).click();
    await expect(page.getByLabel('Password', { exact: true })).toHaveCount(0);
    await page.getByLabel('Recovery code').fill('SAMPL-E0000');
    await page.getByRole('button', { name: 'Open the drive' }).click();
    await expect(page.getByRole('heading', { name: 'Family papers' })).toBeVisible();
  });
});

test.describe('an open drive', () => {
  test.beforeEach(({ page }) => unlock(page));

  test('shows folders, and the way back', async ({ page }) => {
    await page.getByRole('button', { name: 'Passport scans', exact: true }).click();
    await expect(page.getByText('Ada.jpg')).toBeVisible();
    await expect(page.getByText('Insurance.pdf')).toHaveCount(0);
    await page.getByRole('button', { name: 'All files' }).click();
    await expect(page.getByText('Insurance.pdf')).toBeVisible();
    await noProblems(page);
  });

  test('removing something takes a second click', async ({ page }) => {
    await page.getByRole('button', { name: 'Remove Insurance.pdf' }).click();
    await page.getByRole('button', { name: 'Keep it' }).click();
    await expect(page.getByText('Insurance.pdf')).toBeVisible();
    await page.getByRole('button', { name: 'Remove Insurance.pdf' }).click();
    await page.getByRole('button', { name: 'Remove for good' }).click();
    await expect(page.getByRole('status')).toContainText('Insurance.pdf is removed');
  });

  test('originals stay unless asked', async ({ page }) => {
    const box = page.getByRole('checkbox', { name: /Delete the originals/ });
    await expect(box).not.toBeChecked();
    await page.getByRole('button', { name: 'Add files' }).click();
    await expect(page.getByRole('status')).toHaveText('1 file encrypted onto the drive.');
    await expect(page.getByText('Sample letter.docx')).toBeVisible();
  });

  test('can be locked, and checked for damage', async ({ page }) => {
    await page.getByRole('button', { name: 'Check every file' }).click();
    await expect(page.getByRole('status')).toContainText('Nothing is damaged.');
    await page.getByRole('button', { name: 'Lock the drive' }).click();
    await expect(page.getByRole('heading', { name: 'USB drives' })).toBeVisible();
  });
});

test.describe('the app that travels on a stick', () => {
  test('can be added', async ({ page }) => {
    await page.goto('/#/drive');
    await page.getByRole('button', { name: 'Add the small app that opens it on PCs without Hüter' }).click();
    await expect(page.getByText('Opens on PCs without Hüter, with')).toBeVisible();
  });

  test('is pointed out when it was swapped', async ({ page }) => {
    await page.goto('/?swapped-app#/drive');
    await expect(page.getByRole('alert')).toContainText("Don't type your password into it.");
    await noProblems(page);
    await page.getByRole('button', { name: 'Replace it' }).click();
    await expect(page.getByRole('alert')).toHaveCount(0);
  });
});

test.describe('a stick with files beside the drive', () => {
  test('is pointed out, and moved in after a second click', async ({ page }) => {
    await page.goto('/?loose#/drive');
    await expect(page.getByRole('alert')).toContainText('Not everything on this stick is encrypted');
    await page.getByRole('button', { name: 'Open Family papers' }).click();
    await page.getByLabel('Password', { exact: true }).fill('sample password');
    await page.getByLabel('6-digit code from your authenticator app').fill('123456');
    await page.getByRole('button', { name: 'Open the drive' }).click();
    await expect(page.getByRole('alert')).toContainText('Holiday photos, notes.txt');

    await page.getByRole('button', { name: 'Move into the drive…' }).click();
    await expect(page.getByRole('alert')).toContainText('only then removed from the stick');
    await noProblems(page);
    await page.getByRole('button', { name: 'Not now' }).click();
    await expect(page.getByRole('button', { name: 'Move into the drive', exact: true })).toHaveCount(0);

    await page.getByRole('button', { name: 'Move into the drive…' }).click();
    await page.getByRole('button', { name: 'Move into the drive', exact: true }).click();
    await expect(page.getByText('2 files moved into the encrypted drive.')).toBeVisible();
    await expect(page.getByRole('alert')).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Holiday photos', exact: true })).toBeVisible();
  });
});

test('a new drive on a stick gets the app that opens it elsewhere', async ({ page }) => {
  await page.goto('/#/drive');
  await page.getByRole('button', { name: 'Add an encrypted drive to HOLIDAY' }).click();
  await expect(page.getByText('"Open Huter Drive", a small app, goes next to it.')).toBeVisible();
  await expect(page.getByText('offers to move the files already on the stick')).toBeVisible();
});

test('says what to do when nothing is plugged in', async ({ page }) => {
  await page.goto('/?sample=empty#/drive');
  await expect(page.getByText('No USB drive is plugged in.')).toBeVisible();
});

test('the form fits a narrow window with large text', async ({ page }) => {
  await page.setViewportSize({ width: 480, height: 800 });
  await page.goto('/#/drive');
  await page.addStyleTag({ content: 'html { font-size: 32px }' });
  await page.getByRole('button', { name: 'Add an encrypted drive to HOLIDAY' }).click();
  await page.getByRole('button', { name: 'Show the QR code' }).click();
  const main = page.getByRole('main');
  expect(await main.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(0);
});
