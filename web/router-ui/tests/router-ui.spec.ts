import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

// A pretend router answers /ubus. The real one is tested in tests/router.

async function router(page: Page, { loses = false } = {}) {
  const calls: string[] = [];
  let spots = [{ id: 'upnp-on', risk: 'attention', details: {}, fix: { security: { upnp: false } } }];
  let device = { mac: '02:00:00:00:00:01', host: 'unknown-phone', zone: 'home', online: true, known: false, paused: false, paused_by_hand: false };
  let backups: { id: number; at: number; reason: string }[] = [];
  let kept = 0;
  await page.route('**/ubus', async (route) => {
    const [session, object, method, args] = route.request().postDataJSON().params;
    const ok = (value: unknown) => route.fulfill({ json: { jsonrpc: '2.0', id: 1, result: [0, value] } });
    calls.push(`${object}.${method}`);
    if (object === 'session') {
      return args.password === 'right password' ? ok({ ubus_rpc_session: 'a'.repeat(32) }) : route.fulfill({ json: { result: [6] } });
    }
    expect(session).toBe('a'.repeat(32));
    switch (method) {
      case 'info':
        return ok({ board: { model: 'Sample Router', version: '25.12.7' }, internet: { up: true }, last_change: kept ? { id: kept, result: 'kept' } : null });
      case 'audit':
        return ok({ findings: spots });
      case 'devices':
        return ok({ devices: [device] });
      case 'backups':
        return ok({ backups });
      case 'bundle':
        return ok({ bundle: null });
      case 'device_set':
        device = { ...device, ...(args.known === undefined ? {} : { known: args.known }), ...(args.paused === undefined ? {} : { paused: args.paused, paused_by_hand: args.paused }) };
        return ok({});
      case 'apply':
        expect(args.bundle.security).toEqual({ upnp: false });
        expect(args.bundle.format).toBe('hueter-router-bundle');
        return ok({ id: 7, seconds: 90, changes: [] });
      case 'keep': {
        // The first answer can get lost while the web server restarts.
        const first = kept === 0;
        kept = args.id;
        spots = [];
        backups = [{ id: 7, at: 1_797_924_600, reason: 'change' }];
        if (loses && first) return route.abort();
        return ok({ result: loses ? 'gone' : 'kept' });
      }
      case 'restore':
        return ok({ error: 'no-change' });
    }
    return ok({});
  });
  return calls;
}

async function noProblems(page: Page) {
  const { violations } = await new AxeBuilder({ page })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice'])
    .analyze();
  expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.html).join(' | ')}`)).toEqual([]);
}

async function logIn(page: Page, password = 'right password') {
  await page.goto('/');
  await page.getByLabel("The router's password").fill(password);
  await page.getByRole('button', { name: 'Log in' }).click();
}

test('a wrong password gets nothing', async ({ page }) => {
  await router(page);
  await page.goto('/');
  await noProblems(page);
  await logIn(page, 'wrong');
  await expect(page.getByRole('alert')).toContainText("isn't right");
  await expect(page.getByRole('heading', { name: 'Devices' })).toHaveCount(0);
});

test('a weak spot is repaired with the same apply and keep steps', async ({ page }) => {
  const calls = await router(page);
  await logIn(page);
  await expect(page.getByRole('heading', { name: 'Programs may open ports by themselves' })).toBeVisible();
  await noProblems(page);
  await page.getByRole('button', { name: 'Turn off' }).click();
  await expect(page.getByText('Nothing to fix.')).toBeVisible();
  expect(calls).toContain('hueter.keep');
  await page.getByRole('button', { name: 'Go back to this' }).click();
  await page.getByRole('button', { name: 'Go back', exact: true }).click();
  await expect(page.getByRole('alert')).toContainText('already has these settings');
});

test('a lost "kept" answer is not taken for the router going back', async ({ page }) => {
  await router(page, { loses: true });
  await logIn(page);
  await page.getByRole('button', { name: 'Turn off' }).click();
  await expect(page.getByText('Nothing to fix.')).toBeVisible();
  await expect(page.getByRole('alert')).toHaveCount(0);
});

test('a new device can be claimed and paused', async ({ page }) => {
  await router(page);
  await logIn(page);
  await page.getByRole('button', { name: "It's mine: unknown-phone" }).click();
  await expect(page.getByRole('button', { name: "It's mine: unknown-phone" })).toHaveCount(0);
  await page.getByRole('button', { name: 'Pause unknown-phone' }).click();
  await expect(page.getByRole('button', { name: 'Resume unknown-phone' })).toBeVisible();
  await noProblems(page);
  await page.getByRole('button', { name: 'Log out' }).click();
  await expect(page.getByLabel("The router's password")).toBeVisible();
});
