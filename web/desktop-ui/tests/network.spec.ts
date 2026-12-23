import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

// These run against the pretend home in src/modules/network/sample.ts. The real
// commands are tested in apps/desktop/tests/network.rs, crates/hu-netscan,
// crates/hu-netspeed, crates/hu-firewall and tests/network.

const TABS = ['Devices', 'Open doors', 'Speed', 'Apps', 'Wi-Fi and DNS', 'Firewall and travel'];

async function open(page: Page, tab: string) {
  await page.goto('/#/network');
  await page.getByRole('tab', { name: tab }).click();
  await expect(page.getByRole('tabpanel', { name: tab })).toBeVisible();
}

for (const theme of ['night', 'paper']) {
  for (const tab of TABS) {
    test(`${tab} has no accessibility problems in ${theme}`, async ({ page }) => {
      await page.addInitScript((value) => localStorage.setItem('hu-theme', value), theme);
      await open(page, tab);
      await expect(page.getByRole('status').filter({ hasText: '…' })).toHaveCount(0);
      for (const details of await page.locator('details').all()) await details.locator('summary').click();
      const { violations } = await new AxeBuilder({ page })
        .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice'])
        .analyze();
      expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.html).join(' | ')}`)).toEqual([]);
    });
  }
}

test('nothing is cut off sideways in a narrow window with large text', async ({ page }) => {
  await page.setViewportSize({ width: 480, height: 800 });
  for (const tab of TABS) {
    await open(page, tab);
    await page.addStyleTag({ content: 'html { font-size: 32px }' });
    await expect(page.getByRole('status').filter({ hasText: '…' })).toHaveCount(0);
    expect(await page.getByRole('main').evaluate((el) => el.scrollWidth - el.clientWidth), tab).toBeLessThanOrEqual(0);
  }
});

test('the arrow keys move between the tabs', async ({ page }) => {
  await open(page, 'Devices');
  await page.getByRole('tab', { name: 'Devices' }).press('ArrowLeft');
  await expect(page.getByRole('tab', { name: 'Firewall and travel' })).toBeFocused();
  await expect(page.getByRole('heading', { name: 'Travel mode' })).toBeVisible();
});

test('a new device is on the map and can be accepted and named', async ({ page }) => {
  await open(page, 'Devices');
  const map = page.getByRole('group', { name: 'Map of your network' });
  await expect(map.getByRole('button')).toHaveCount(8);
  await map.getByRole('button', { name: /Sample Cameras.*new/ }).click();
  await page.getByLabel('Your name for it').fill('Front door');
  await page.getByRole('button', { name: 'Save the name' }).click();
  await page.getByRole('button', { name: 'I know this device' }).click();
  await expect(map.getByRole('button', { name: 'Front door Camera', exact: true })).toBeVisible();
  await expect(page.getByRole('tab', { name: 'Devices', exact: true })).toBeVisible();
});

test('the first speed test asks first, and can be stopped', async ({ page }) => {
  await open(page, 'Speed');
  await expect(page.getByText('M-Lab publishes every result together with your public IP address')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Test the speed', exact: true })).toHaveCount(0);
  await page.getByRole('button', { name: 'I agree, test the speed' }).click();
  await page.getByRole('button', { name: 'Stop' }).click();
  await expect(page.getByRole('alert')).toHaveText('The test was stopped.');

  await page.getByRole('button', { name: 'I agree, test the speed' }).click();
  await expect(page.getByText('94.6 Mbps').first()).toBeVisible();
  await expect(page.getByRole('button', { name: 'Test the speed', exact: true })).toBeVisible();

  await page.getByRole('button', { name: /take back my yes/ }).click();
  await expect(page.getByRole('button', { name: 'I agree, test the speed' })).toBeVisible();
});

test('what the internet sees is only asked after a yes', async ({ page }) => {
  await open(page, 'Open doors');
  await expect(page.getByText('198.51.100.99')).toHaveCount(0);
  await page.getByRole('button', { name: 'Yes, ask both' }).click();
  await expect(page.getByText('198.51.100.99')).toBeVisible();
});

test('an app can be blocked and unblocked', async ({ page }) => {
  await open(page, 'Apps');
  await page.getByRole('button', { name: 'Block Chess' }).click();
  await expect(page.getByText('First time', { exact: true })).toHaveCount(0);
  await page.getByRole('tab', { name: 'Firewall and travel' }).click();
  await page.getByRole('button', { name: 'Unblock chess.exe' }).click();
  await expect(page.getByRole('button', { name: 'Unblock chess.exe' })).toHaveCount(0);
  await page.getByRole('tab', { name: 'Apps' }).click();
  await expect(page.getByRole('button', { name: 'Block Chess' })).toBeEnabled();
});

test('travel mode goes there and back', async ({ page }) => {
  await open(page, 'Firewall and travel');
  await page.getByRole('button', { name: 'Turn travel mode on' }).click();
  await expect(page.getByText('Public: Windows hides this PC')).toBeVisible();
  await page.getByRole('button', { name: 'End travel mode' }).click();
  await expect(page.getByText('Private: other devices at home')).toBeVisible();
});

test('a country and a list of addresses can be blocked', async ({ page }) => {
  await open(page, 'Firewall and travel');
  await page.getByRole('combobox', { name: 'Country' }).click();
  await page.getByRole('option', { name: 'France' }).click();
  await page.getByRole('button', { name: 'Block this country' }).click();
  await expect(page.getByRole('button', { name: 'Unblock France' })).toBeVisible();

  const block = page.getByRole('button', { name: 'Block these addresses' });
  await page.getByLabel('Name of the list').fill('Ads');
  await page.getByLabel('Addresses, one per line').fill('203.0.113.7\nexample');
  await expect(page.getByText("“example” isn't an address.")).toBeVisible();
  await expect(block).toBeDisabled();
  await page.getByLabel('Addresses, one per line').fill('203.0.113.7\n203.0.113.20 - 203.0.113.30');
  await block.click();
  await expect(page.getByRole('button', { name: 'Unblock Ads' })).toBeVisible();
});

test('a scheduled speed test is off until switched on', async ({ page }) => {
  await open(page, 'Speed');
  await expect(page.getByRole('combobox', { name: /Test by itself/ })).toHaveCount(0);
  await page.getByRole('button', { name: 'I agree, test the speed' }).click();
  const every = page.getByRole('combobox', { name: /Test by itself/ });
  await expect(every).toHaveValue('');
  await every.selectOption('day');
  await expect(every).toHaveValue('day');
});

test('known flaws are only looked up when asked, and are not called certain', async ({ page }) => {
  await page.goto('/#/network');
  await expect(page.getByText('CVE-2000-0000')).toHaveCount(0);
  await page.getByRole('button', { name: 'Check for known flaws' }).click();
  await expect(page.getByText(/CVE-2000-0000/)).toBeVisible();
  await expect(page.getByText(/This doesn't mean\s+a device is open to them/)).toBeVisible();
});
