// What a click brings up is shown beside the control that was clicked, and can be
// seen without scrolling in a window of the app's usual size.
import { expect, type Locator, test, type Page } from '@playwright/test';

test.use({ viewport: { width: 1100, height: 700 } });

/**
 * Stands in for the app. A command listed in `fails` throws what it says, one in
 * `answers` returns it, and no other command is known.
 */
async function standIn(page: Page, answers: Record<string, unknown>, fails: Record<string, unknown> = {}) {
  await page.addInitScript(
    ({ answers, fails }) => {
      Object.assign(window, {
        isTauri: true,
        __TAURI_INTERNALS__: {
          // The title bar asks which window it is in.
          metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
          transformCallback: () => 0,
          invoke: async (command: string) => {
            if (command in fails) throw fails[command];
            if (command in answers) return answers[command];
            if (command.startsWith('plugin:')) return false;
            throw `This stand-in doesn't know ${command}.`;
          },
        },
      });
    },
    { answers, fails },
  );
}

const many = <T>(count: number, make: (number: number) => T) => Array.from({ length: count }, (_, i) => make(i + 1));

/** The last row of a long list, so that the top of the screen is out of sight. */
const row = (page: Page, text: string): Locator => page.getByRole('listitem').filter({ hasText: text });

const DENIED = 'Access is denied.';

test('an update that fails says so in its own row', async ({ page }) => {
  await standIn(
    page,
    {
      updates_list: many(20, (n) => ({ id: `app.${n}`, name: `App ${n}.`, publisher: '', installed: '1', available: '2' })),
    },
    { change_make: { id: '', title: "That didn't work", means: 'The app is open.' } },
  );
  await page.goto('/#/clean/updates');
  await page.getByRole('button', { name: 'Update App 20.' }).click();
  const alert = row(page, 'App 20.').getByRole('alert');
  await expect(alert).toHaveText("That didn't work. The app is open.");
  await expect(alert).toBeInViewport();
});

test('a startup item that stays as it was says why in its own row', async ({ page }) => {
  const items = many(25, (n) => ({
    source: 'run',
    name: `Helper ${n}.`,
    command: '',
    enabled: true,
    needs_admin: false,
    slowed_by_ms: null,
  }));
  await standIn(page, { startup_items: { items, last_start_ms: null, not_measured: null } }, { startup_switch: DENIED });
  await page.goto('/#/clean/startup');
  await page.getByRole('switch', { name: 'Helper 25. starts with Windows' }).click();
  const alert = row(page, 'Helper 25.').getByRole('alert');
  await expect(alert).toHaveText(DENIED);
  await expect(alert).toBeInViewport();
});

test('junk that could not be moved is explained in the bar that stays in sight', async ({ page }) => {
  const group = {
    words: { title: 'Temporary files', means: '', consequence: null, action: null, technical: null },
    key: 'temp',
    rule: 'temp',
    browser: null,
    folder: 'C:\\Temp',
    items: 3,
    bytes: 3000,
    pre_ticked: true,
    needs_admin: false,
    caution: null,
    blocked: null,
    unreadable_folders: 0,
  };
  await standIn(page, { junk_find: { groups: [group], recycle_bin: null } }, { junk_clean: DENIED });
  await page.goto('/#/clean/junk');
  await page.getByRole('button', { name: 'Look for junk' }).click();
  const bar = page.getByRole('group', { name: 'Your choice' });
  await bar.getByRole('button', { name: 'Move them away' }).click();
  await expect(bar.getByRole('alert')).toHaveText(DENIED);
  await expect(page.getByRole('alert')).toHaveCount(1);
});

test('an app that could not be blocked says why under its name', async ({ page }) => {
  const apps = many(20, (n) => ({ name: `Program ${n}.`, path: `C:\\Apps\\program${n}.exe`, connections: [] }));
  const protection = {
    ready: true,
    networks: [],
    rules: [],
    refuses_all: { public: false, private: false, work: false },
    travelling: false,
    locked_down: false,
  };
  await standIn(page, { network_apps: { apps, new: [] }, network_protection: protection }, { network_block: DENIED });
  await page.goto('/#/network');
  await page.getByRole('tab', { name: 'Apps' }).click();
  await page.getByRole('button', { name: 'Block Program 20.' }).click();
  const alert = row(page, 'Program 20.').getByRole('alert');
  await expect(alert).toContainText(DENIED);
  await expect(alert).toBeInViewport();
});

test('a file deleted from a long quarantine is reported where it was', async ({ page }) => {
  const items = many(15, (n) => ({
    id: `item-${n}`,
    path: `C:\\Users\\Sam\\Downloads\\file${n}.exe`,
    bytes: 100,
    detections: [],
    since: '2026-12-20T20:10:00Z',
    state: 'held',
  }));
  await standIn(page, { quarantine_items: items, quarantine_delete: items.slice(0, -1) });
  await page.goto('/#/scan/quarantine');
  const last = row(page, 'file15.exe');
  await last.getByRole('button', { name: 'Delete it' }).click();
  await last.getByRole('button', { name: 'Delete for good' }).click();
  const said = page.getByRole('status').filter({ hasText: 'file15.exe is deleted for good.' });
  await expect(said).toBeInViewport();
});

test('undoing the oldest change is answered beside it', async ({ page }) => {
  const changes = many(20, (n) => ({
    id: `change-${n}`,
    words: { title: `Change ${n}.`, means: '', consequence: null, action: null, technical: null },
    held: null,
    at: '2026-12-20T20:10:00Z',
    can_undo: true,
    undone: false,
  }));
  const history = { changes, missing: null };
  await standIn(page, { changes: history, change_undo: history });
  await page.goto('/#/undo');
  const last = page.getByRole('article').filter({ hasText: 'Change 20.' });
  await last.getByRole('button', { name: 'Undo' }).click();
  await expect(last.getByRole('status')).toHaveText('The setting is back to what it was.');
  await expect(last.getByRole('status')).toBeInViewport();
});

test('a step that could not be ticked says so under it', async ({ page }) => {
  const steps = many(20, (n) => ({ id: `step-${n}`, text: `Step ${n}.`, why: 'It helps.', done: false }));
  const guide = {
    id: 'data-brokers-au',
    title: 'Opt out',
    intro: '',
    checked: 'today',
    sections: [{ id: 'all', title: 'All', steps }],
  };
  await standIn(page, { guides: [guide] }, { guide_tick: { code: 'denied', text: DENIED } });
  await page.goto('/#/privacy/opt-out');
  await page.getByRole('checkbox', { name: 'Step 20.' }).click();
  const alert = row(page, 'Step 20.').getByRole('alert');
  await expect(alert).toContainText(DENIED);
  await expect(alert).toBeInViewport();
});

// The rest run on the made-up PC that a plain browser shows.

test('a settings page that does not open is reported in its own section', async ({ page }) => {
  await page.goto('/#/privacy/apps');
  const last = page.getByRole('region', { name: 'Contacts' });
  await last.getByRole('button', { name: 'Open contacts settings' }).click();
  await expect(last.getByRole('alert')).toContainText('can’t open Windows settings');
  await expect(last.getByRole('alert')).toBeInViewport();
});

test('the startup list that does not open is reported beside its button', async ({ page }) => {
  await page.goto('/#/clean/startup');
  const shared = page.getByRole('region', { name: 'For everyone on this PC' });
  await shared.getByRole('button', { name: "Open Windows' startup list" }).click();
  await expect(shared.getByRole('alert')).toContainText('can’t open Windows settings');
  await expect(shared.getByRole('alert')).toBeInViewport();
});

test('a click in the list of what happened is answered under that event', async ({ page }) => {
  await page.goto('/#/scan/activity');
  const tool = row(page, 'AnyDesk');
  await tool.getByRole('button', { name: 'Open installed apps' }).click();
  await expect(tool.getByRole('alert')).toContainText('can’t open Windows settings');
  await tool.getByRole('button', { name: "Don't tell me about this again" }).click();
  await expect(tool.getByRole('status')).toContainText("Hüter won't interrupt you about this again.");
  await expect(tool.getByRole('status')).toBeInViewport();
});

test('saving for the family is answered by the save button', async ({ page }) => {
  await page.goto('/#/family');
  await page.getByRole('button', { name: 'Add a person' }).click();
  await page.getByLabel('Name', { exact: true }).fill('Kid');
  await page.getByLabel('Family tablet').check();
  await page.getByRole('button', { name: 'Save to the router' }).click();
  const said = page.locator('form').getByRole('status');
  await expect(said).toHaveText('Blocking is on.');
  await expect(said).toBeInViewport();
});

test('a refused password is reported by the button that sent it', async ({ page }) => {
  await page.goto('/?router=bare#/router/away');
  await page.getByLabel("The router's main password", { exact: true }).fill('wrong');
  await page.getByRole('button', { name: 'Install WireGuard' }).click();
  const form = page.locator('form').filter({ has: page.getByRole('button', { name: 'Install WireGuard' }) });
  await expect(form.getByRole('alert')).toContainText('refused that password');
  await expect(form.getByRole('alert')).toBeInViewport();
});

test('the changes a router would make are brought into view', async ({ page }) => {
  await page.goto('/#/router/wifi');
  await page.getByLabel('Addresses never to block, one per line').fill('203.0.113.7');
  const review = page.getByRole('button', { name: 'Review changes' });
  // With the button at the foot of the window, the list it brings up starts below it.
  await review.evaluate((button) => button.scrollIntoView({ block: 'end' }));
  await review.click();
  await expect(page.getByRole('group', { name: 'What will change' })).toBeInViewport({ ratio: 1 });
});

test('a model that is not clear enough is reported in the part that asked', async ({ page }) => {
  await page.goto('/?router=none#/router');
  const card = page.locator('section').filter({ has: page.getByRole('button', { name: 'Find OpenWrt for it' }) });
  await page.getByLabel('Model and hardware version').fill('TP-Link Archer AX23');
  await page.getByRole('button', { name: 'Find OpenWrt for it' }).click();
  await expect(card.getByRole('alert')).toContainText('several hardware versions');
  await expect(card.getByRole('alert')).toBeInViewport();
});

test('files moved to quarantine are reported in the bar that stays in sight', async ({ page }) => {
  await page.goto('/#/scan');
  await page.getByRole('button', { name: 'Start the scan' }).click();
  const bar = page.getByRole('group', { name: 'Your choice' });
  await bar.getByRole('button', { name: 'Move to quarantine' }).click();
  await expect(bar.getByRole('status')).toHaveText('1 file moved to quarantine.');
  await expect(bar.getByRole('status')).toBeInViewport();
});

test('a folder that does not open is reported in the row of its file', async ({ page }) => {
  await page.goto('/#/scan/secrets');
  await page.getByRole('button', { name: 'Find secret files' }).click();
  const file = row(page, 'server.pem');
  await file.getByRole('button', { name: 'Open its folder' }).click();
  await expect(file.getByRole('alert')).toContainText('can’t open folders');
  await expect(file.getByRole('alert')).toBeInViewport();
});

test('a file removed from a drive is reported where it was', async ({ page }) => {
  await page.goto('/#/drive');
  await page.getByRole('button', { name: 'Open Family papers' }).click();
  await page.getByLabel('Password', { exact: true }).fill('sample password');
  await page.getByLabel('6-digit code from your authenticator app').fill('123456');
  await page.getByRole('button', { name: 'Open the drive' }).click();
  await page.getByRole('button', { name: 'Remove Insurance.pdf' }).click();
  await page.getByRole('button', { name: 'Remove for good' }).click();
  const said = page.getByRole('listitem').getByRole('status');
  await expect(said).toContainText('Insurance.pdf is removed');
  await expect(said).toBeInViewport();
});

test('a certificate list that could not be read says so under its button', async ({ page }) => {
  await standIn(page, {}, { root_certificates: DENIED });
  await page.goto('/#/protect');
  const card = page.getByRole('region', { name: 'Trusted root certificates' });
  await card.getByRole('button', { name: 'Check the list again' }).click();
  await expect(card.getByRole('alert')).toHaveText(DENIED);
  await expect(card.getByRole('alert')).toBeInViewport();
});

test('a sandbox that is not there is said under its button', async ({ page }) => {
  await standIn(
    page,
    { sandbox_state: { installed: false, picked: 'C:\\Users\\sam\\Downloads\\a.pdf' } },
    { sandbox_open: { code: 'missing', text: "Windows Sandbox isn't on this PC." } },
  );
  await page.goto('/#/scan');
  await page.getByRole('button', { name: 'Open in Windows Sandbox' }).click();
  const alert = page.getByRole('region', { name: 'Open a file in Windows Sandbox' }).getByRole('alert');
  await expect(alert).toHaveText("Windows Sandbox isn't on this PC.");
  await expect(alert).toBeInViewport();
});
