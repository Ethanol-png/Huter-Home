import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

// These run against the pretend router in src/modules/router/sample.ts. The real
// commands are tested in apps/desktop/tests/router.rs and crates/hu-router.

async function noProblems(page: Page) {
  const { violations } = await new AxeBuilder({ page })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice'])
    .analyze();
  expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.html).join(' | ')}`)).toEqual([]);
}

test('a weak spot has a button only when Hüter can repair it', async ({ page }) => {
  await page.goto('/#/router');
  await expect(page.getByRole('heading', { name: 'Sample Router AX' })).toBeVisible();
  await noProblems(page);
  await page.getByRole('button', { name: 'Turn off' }).click();
  await expect(page.getByText('Programs may open ports by themselves')).toHaveCount(0);
  await expect(page.getByText('No Wi-Fi for guests')).toBeVisible();
});

test('the changes are listed before anything is sent', async ({ page }) => {
  await page.goto('/#/router/wifi');
  await noProblems(page);
  await page.getByLabel('Turn on the guest network').check();
  await page.getByLabel('Guest Wi-Fi name').fill('Visitors');
  await page.getByLabel('Guest Wi-Fi password', { exact: true }).fill('a long password');
  await page.getByRole('button', { name: 'Review changes' }).click();
  const plan = page.getByRole('group', { name: 'What will change' });
  await expect(plan.getByText('The guest network')).toBeVisible();
  await noProblems(page);
  await plan.getByRole('button', { name: 'Change the router' }).click();
  await expect(plan).toHaveCount(0);
  await expect(page.getByLabel('Turn on the guest network')).toBeChecked();
  // The password doesn't come back.
  await expect(page.getByLabel('Guest Wi-Fi password', { exact: true })).toHaveValue('');
});

test('blocking known criminal networks says what the router really does', async ({ page }) => {
  await page.goto('/#/router/wifi');
  await expect(page.getByLabel('Block known criminal networks')).toBeChecked();
  await expect(page.getByText('Blocking 1800 listed networks.')).toBeVisible();
  await expect(page.getByText('Stopped since the firewall last started: 12.')).toBeVisible();
  await page.getByLabel('Addresses never to block, one per line').fill('203.0.113.7');
  await noProblems(page);
  await page.getByRole('button', { name: 'Review changes' }).click();
  await expect(page.getByRole('group', { name: 'What will change' }).getByText('Blocking of known criminal networks')).toBeVisible();
});

test('nothing to change is said plainly', async ({ page }) => {
  await page.goto('/#/router/wifi');
  await page.getByRole('button', { name: 'Review changes' }).click();
  await expect(page.getByRole('alert')).toContainText('already has these settings');
});

test('a new device can be claimed, paused and given a bedtime', async ({ page }) => {
  await page.goto('/#/router/devices');
  await expect(page.getByText('New', { exact: true })).toBeVisible();
  await noProblems(page);
  await page.getByRole('button', { name: "It's mine: unknown-phone" }).click();
  await expect(page.getByText('New', { exact: true })).toHaveCount(0);
  await page.getByRole('button', { name: 'Pause unknown-phone' }).click();
  await expect(page.getByText('Paused', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Resume unknown-phone' }).click();
  await page.getByRole('button', { name: 'Details of unknown-phone' }).click();
  await noProblems(page);
  await page.getByRole('button', { name: 'Save bedtime' }).click();
  await expect(page.getByText('Bedtime 21:00–07:00')).toHaveCount(2);
});

test('the VPN code is shown once', async ({ page }) => {
  await page.goto('/#/router/away');
  await page.getByLabel('Name of the device').fill('Laptop');
  await page.getByRole('button', { name: 'Add it and show the code' }).click();
  const code = page.getByRole('img', { name: 'QR code with the VPN settings for Laptop' });
  await expect(code).toBeVisible();
  await noProblems(page);
  await page.getByRole('button', { name: "I've added it" }).click();
  await expect(code).toHaveCount(0);
  await expect(page.getByText('Laptop', { exact: true })).toBeVisible();
});

test('a router without WireGuard can be given it, with the main password', async ({ page }) => {
  await page.goto('/?router=bare#/router/away');
  await expect(page.getByLabel('Name of the device')).toHaveCount(0);
  await noProblems(page);
  await page.getByLabel("The router's main password", { exact: true }).fill('wrong');
  await page.getByRole('button', { name: 'Install WireGuard' }).click();
  await expect(page.getByRole('alert')).toContainText('refused that password');
  await page.getByLabel("The router's main password", { exact: true }).fill('sample password');
  await page.getByRole('button', { name: 'Install WireGuard' }).click();
  await expect(page.getByLabel('Name of the device')).toBeVisible();
});

test('an update needs the main password and the name on the label', async ({ page }) => {
  await page.goto('/#/router/updates');
  await noProblems(page);
  await page.getByRole('button', { name: 'Look for an update' }).click();
  await page.getByLabel("The router's main password", { exact: true }).fill('wrong');
  await page.getByRole('button', { name: 'Download and check' }).click();
  await expect(page.getByRole('alert')).toContainText('refused that password');
  await page.getByLabel("The router's main password", { exact: true }).fill('sample password');
  await page.getByRole('button', { name: 'Download and check' }).click();
  const install = page.getByRole('button', { name: 'Install it now' });
  await expect(install).toBeDisabled();
  await page.getByLabel('Type what the label under the router says').fill('Sample Router AX v1');
  await noProblems(page);
  await install.click();
  await expect(page.getByText('The router runs the new version')).toBeVisible();
});

test('going back and forgetting take a second click', async ({ page }) => {
  await page.goto('/#/router/updates');
  const back = page.getByRole('button', { name: 'Go back to this' });
  await expect(back).toHaveCount(2);
  await back.first().click();
  await page.getByRole('button', { name: 'Go back', exact: true }).click();
  await expect(back).toHaveCount(1);
  await page.getByRole('button', { name: 'Forget this router' }).click();
  await page.getByRole('button', { name: 'Forget it' }).click();
  await expect(page.getByRole('heading', { name: 'Connect your router' })).toBeVisible();
});

test('a new router is set up with a password typed twice', async ({ page }) => {
  await page.goto('/?router=none#/router');
  await noProblems(page);
  await page.getByRole('button', { name: 'Look', exact: true }).click();
  await expect(page.getByText('It has no password yet.')).toBeVisible();
  const setUp = page.getByRole('button', { name: 'Set up this router' });
  await page.getByLabel('Choose a password for your router', { exact: true }).fill('a long password');
  await page.getByLabel('Password again', { exact: true }).fill('a long passwor');
  await expect(setUp).toBeDisabled();
  await page.getByLabel('Password again', { exact: true }).fill('a long password');
  await noProblems(page);
  await setUp.click();
  await expect(page.getByRole('heading', { name: 'Sample Router AX' })).toBeVisible();
});

test('a router with its maker’s software gets a checked file and steps', async ({ page }) => {
  await page.goto('/?router=none#/router');
  const model = page.getByLabel('Model and hardware version');
  await model.fill('TP-Link Archer AX23');
  await page.getByRole('button', { name: 'Find OpenWrt for it' }).click();
  await expect(page.getByRole('alert')).toContainText('several hardware versions');
  await model.fill('TP-Link Archer AX23 v1');
  await page.getByRole('button', { name: 'Find OpenWrt for it' }).click();
  await page.getByRole('button', { name: 'Save the file' }).click();
  await expect(page.getByText("Don't unplug the router.")).toBeVisible();
  await noProblems(page);
});

test('any router can have its open ports closed and opened again', async ({ page }) => {
  await page.goto('/?router=none#/router');
  await page.getByRole('button', { name: 'Look for open ports' }).click();
  await page.getByRole('button', { name: 'Close UDP port 27015' }).click();
  await expect(page.getByText('Nothing is open.')).toBeVisible();
  await page.getByRole('button', { name: 'Open again: UDP port 27015' }).click();
  await expect(page.getByRole('button', { name: 'Close UDP port 27015' })).toBeVisible();
  await page.getByLabel('Password of the FRITZ!Box', { exact: true }).fill('x');
  await page.getByRole('button', { name: 'Read status' }).click();
  await expect(page.getByText('FRITZ!Box Sample')).toBeVisible();
  await noProblems(page);
});

test('a router that is off says so and can be forgotten', async ({ page }) => {
  await page.goto('/?router=away#/router');
  await expect(page.getByRole('heading', { name: "Can't reach your router" })).toBeVisible();
  await noProblems(page);
  await page.getByRole('button', { name: 'Forget this router' }).click();
  await expect(page.getByRole('heading', { name: 'Connect your router' })).toBeVisible();
});

for (const path of ['', 'wifi', 'devices', 'updates']) {
  test(`nothing is cut off in a narrow window with large text on router/${path}`, async ({ page }) => {
    await page.setViewportSize({ width: 480, height: 800 });
    await page.goto(`/#/router/${path}`);
    await expect(page.getByRole('navigation', { name: 'Router' })).toBeVisible();
    await page.addStyleTag({ content: 'html { font-size: 32px }' });
    const main = page.getByRole('main');
    expect(await main.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(0);
  });
}
