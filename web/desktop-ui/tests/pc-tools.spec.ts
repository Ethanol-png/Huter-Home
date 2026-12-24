import { expect, test } from '@playwright/test';

test('only harmless junk is ticked, and nothing goes without a click', async ({ page }) => {
  await page.goto('/#/clean/junk');
  await page.getByRole('button', { name: 'Look for junk' }).click();
  await expect(page.getByRole('checkbox', { name: 'Temporary files, Windows and apps' })).toBeChecked();
  await expect(page.getByRole('checkbox', { name: 'Cookies, Chrome' })).not.toBeChecked();
  await expect(page.getByRole('checkbox', { name: 'Browsing history, Chrome' })).not.toBeChecked();
  await expect(page.getByRole('main')).toContainText('Signs you out of every website');
  await expect(page.getByRole('group', { name: 'Your choice' })).toContainText('1,207 files, 2.7 GB');
});

test('an open browser is left alone', async ({ page }) => {
  await page.goto('/#/clean/junk');
  await page.getByRole('button', { name: 'Look for junk' }).click();
  await expect(page.getByRole('region', { name: 'Edge' })).toContainText('Edge is open. Close it, then look again.');
  await expect(page.getByRole('checkbox', { name: 'Saved website files, Edge' })).toBeDisabled();
});

test('a single file can be kept', async ({ page }) => {
  await page.goto('/#/clean/junk');
  await page.getByRole('button', { name: 'Look for junk' }).click();
  await page.getByText('See 3 files').click();
  await page.getByRole('checkbox', { name: 'file-2.tmp' }).uncheck();
  const group = page.getByRole('checkbox', { name: 'App crash records, Windows and apps' });
  await expect(group).toHaveJSProperty('indeterminate', true);
  await expect(page.getByRole('group', { name: 'Your choice' })).toContainText('1,206 files');
  await group.check();
  await expect(page.getByRole('checkbox', { name: 'file-2.tmp' })).toBeChecked();
  await expect(page.getByRole('group', { name: 'Your choice' })).toContainText('1,207 files');
});

test('moved files can be put back at once', async ({ page }) => {
  await page.goto('/#/clean/junk');
  await page.getByRole('button', { name: 'Look for junk' }).click();
  await page.getByRole('button', { name: 'Move them away' }).click();
  await expect(page.getByRole('heading', { name: '2.7 GB moved out of the way' })).toBeVisible();
  await page.getByText('1 file left alone').click();
  await expect(page.getByRole('main')).toContainText('open.log');
  await page.getByRole('button', { name: 'Put them back' }).click();
  await expect(page.getByRole('heading', { name: '1,207 files put back.' })).toBeVisible();
});

test('deleting for good takes a second click', async ({ page }) => {
  await page.goto('/#/undo');
  const cleaned = page.getByRole('article').filter({ hasText: 'Cleaned up junk' });
  await cleaned.getByRole('button', { name: 'Free the space now' }).click();
  await expect(cleaned).toContainText("It can't be undone.");
  await cleaned.getByRole('button', { name: 'Keep them' }).click();
  await expect(cleaned).toBeVisible();
  await cleaned.getByRole('button', { name: 'Free the space now' }).click();
  await cleaned.getByRole('button', { name: 'Delete for good' }).click();
  await expect(page.getByRole('status')).toHaveText('2.1 GB of space is free now.');
  await expect(cleaned).toHaveCount(0);
});

test('the recycle bin is never emptied by one click', async ({ page }) => {
  await page.goto('/#/clean/junk');
  await page.getByRole('button', { name: 'Look for junk' }).click();
  const bin = page.getByRole('region', { name: 'Recycle bin' });
  await bin.getByRole('button', { name: 'Empty the recycle bin' }).click();
  await expect(bin).toContainText('for good');
  await bin.getByRole('button', { name: 'Empty it for good' }).click();
  await expect(bin).toHaveCount(0);
});

test('one copy of a duplicate always stays', async ({ page }) => {
  await page.goto('/#/clean/duplicates');
  await page.getByRole('button', { name: 'Find duplicates' }).click();
  const copies = page.getByRole('region', { name: 'IMG_2204.HEIC' }).getByRole('checkbox');
  await expect(copies).toHaveCount(3);
  await copies.nth(0).check();
  await copies.nth(2).check();
  await expect(copies.nth(1)).toBeDisabled();
  await expect(page.getByRole('region', { name: 'IMG_2204.HEIC' })).toContainText('Stays');
  await copies.nth(0).uncheck();
  await expect(copies.nth(1)).toBeEnabled();
});

test("files of Windows can't be picked", async ({ page }) => {
  await page.goto('/#/clean/big-files');
  await page.getByRole('button', { name: 'Find big files' }).click();
  await expect(page.getByRole('checkbox', { name: 'C:\\Windows\\MEMORY.DMP' })).toBeDisabled();
  await expect(page.getByRole('button', { name: 'Move them away' })).toBeDisabled();
});

test('a search can be stopped', async ({ page }) => {
  await page.goto('/#/clean/map');
  await page.getByRole('button', { name: 'Measure folders' }).click();
  await page.getByRole('button', { name: 'Stop' }).click();
  await expect(page.getByRole('main')).toContainText('C:\\');
  await expect(page.getByRole('button', { name: 'Stop' })).toHaveCount(0);
});

test('a search goes on while another screen is open', async ({ page }) => {
  await page.goto('/#/clean/map');
  await page.getByRole('button', { name: 'Measure folders' }).click();
  await page.getByRole('link', { name: 'Speed test' }).click();
  await page.getByRole('link', { name: 'Disk map' }).click();
  await expect(page.getByText('Program Files')).toBeVisible();
});

test('unused program folders are listed, and nothing there can remove one', async ({ page }) => {
  await page.goto('/#/clean/apps');
  await page.getByRole('button', { name: 'Look', exact: true }).click();
  const found = page.getByRole('list', { name: 'Folders that may be unused' });
  await expect(found.getByRole('listitem')).toHaveCount(2);
  await expect(found.getByRole('listitem').first()).toContainText('OldRecorder');
  await expect(found.getByRole('button')).toHaveCount(0);
});

test('removing an app takes two clicks, and its leftovers need ticks', async ({ page }) => {
  await page.goto('/#/clean/apps');
  await expect(page.getByRole('button', { name: 'Remove Audio Driver' })).toHaveCount(0);
  await page.getByRole('searchbox', { name: 'Search apps' }).fill('lightbox');
  await expect(page.getByRole('main').getByRole('listitem').getByRole('heading')).toHaveText(['Old Photo Studio']);
  await page.getByRole('button', { name: 'Remove Old Photo Studio' }).click();
  await expect(page.getByRole('group', { name: 'Remove Old Photo Studio' })).toContainText("can't bring the app back");
  await page.getByRole('button', { name: 'Start the uninstaller' }).click();
  await expect(page.getByRole('heading', { name: 'Old Photo Studio is being removed' })).toBeVisible();

  await expect(page.getByRole('heading', { name: 'Old Photo Studio is gone. This stayed behind.' })).toBeVisible();
  for (const box of await page.getByRole('checkbox').all()) await expect(box).not.toBeChecked();
  const clear = page.getByRole('button', { name: 'Clear them up' });
  await expect(clear).toBeDisabled();
  await page.getByText("1 more thing Hüter can't remove").click();
  await expect(page.getByRole('main')).toContainText('it needs administrator rights');
  await page.getByRole('checkbox', { name: 'Desktop' }).check();
  await page.getByRole('checkbox', { name: 'HKEY_CURRENT_USER' }).check();
  await clear.click();
  await expect(page.getByRole('main')).toContainText('1 registry key was removed.');
  await page.getByRole('button', { name: 'Back to the apps' }).click();
  await expect(page.getByRole('heading', { name: 'Text Editor' })).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Old Photo Studio' })).toHaveCount(0);
});

test('closing the uninstaller early leads back to the list', async ({ page }) => {
  await page.goto('/#/clean/apps');
  await page.getByRole('button', { name: 'Remove Harbour Tycoon' }).click();
  await page.getByRole('button', { name: 'Start the uninstaller' }).click();
  await page.getByRole('button', { name: 'I closed the uninstaller' }).click();
  await expect(page.getByRole('button', { name: 'Remove Harbour Tycoon' })).toBeVisible();
});

test('a startup item can be switched off and on', async ({ page }) => {
  await page.goto('/#/clean/startup');
  const teams = page.getByRole('switch', { name: 'Teams starts with Windows' });
  await expect(teams).toBeChecked();
  await teams.click();
  await expect(teams).not.toBeChecked();
  await teams.click();
  await expect(teams).toBeChecked();
  await expect(page.getByRole('switch', { name: /SecurityHealth/ })).toHaveCount(0);
});

test('the speed test says what it skipped', async ({ page }) => {
  await page.goto('/#/clean/speed');
  await page.getByRole('button', { name: 'Test again' }).click();
  await expect(page.getByRole('status').filter({ hasText: 'Leave the PC alone' })).toBeVisible();
  await expect(page.getByRole('table')).toContainText('As usual');
  await expect(page.getByRole('main')).toContainText("Drive E: wasn't tested");
});

test('a drive that hides its health is never called good', async ({ page }) => {
  await page.goto('/#/clean/this-pc');
  const card = (name: string) => page.getByRole('article').filter({ has: page.getByRole('heading', { name }) });
  await expect(card('Fast Disk Pro')).toContainText('Rated life used 4%');
  await expect(card('Old Reliable')).toContainText('Windows found damage in the file system.');
  await expect(card('USB Stick')).toContainText("This drive doesn't share its health data");
  await expect(card('USB Stick').getByRole('img', { name: 'Good' })).toHaveCount(0);
});

test('the serial number stays hidden until asked for', async ({ page }) => {
  await page.goto('/#/clean/this-pc');
  await expect(page.getByRole('main')).toContainText('Windows 11 Home');
  await expect(page.getByRole('main')).not.toContainText('SAMPLE-0001');
  await page.getByRole('button', { name: 'Show the serial number' }).click();
  await expect(page.getByRole('main')).toContainText('SAMPLE-0001');
});

test('a check that failed gets its own place on the Protect screen', async ({ page }) => {
  await page.goto('/#/protect');
  await expect(page.getByRole('region', { name: 'Worth changing' }).getByRole('article')).toHaveCount(2);
  const order = page.getByRole('region', { name: 'In order' });
  await order.getByText('Real-time antivirus').click();
  await expect(order).toContainText('This is made-up text');
});

test('an undo that fails says so beside its button', async ({ page }) => {
  // Stands in for the app: two changes in the list, and putting one back fails.
  await page.addInitScript(() => {
    const change = (id: string, title: string) => ({
      id,
      words: { title, means: '', consequence: null, action: null, technical: null },
      held: null,
      at: '2026-12-20T20:10:00Z',
      can_undo: true,
      undone: false,
    });
    Object.assign(window, {
      isTauri: true,
      __TAURI_INTERNALS__: {
        // The title bar asks which window it is in.
        metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
        transformCallback: () => 0,
        invoke: async (command: string) => {
          if (command === 'changes') return { changes: [change('a', 'First change'), change('b', 'Second change')], missing: null };
          if (command === 'change_undo') throw { id: '', title: "That didn't work", means: 'Nothing was changed.' };
          if (command.startsWith('plugin:')) return false;
          throw 'This stand-in only knows the undo history.';
        },
      },
    });
  });
  await page.goto('/#/undo');
  const second = page.getByRole('article').filter({ hasText: 'Second change' });
  await second.getByRole('button', { name: 'Undo' }).click();
  await expect(second.getByRole('alert')).toHaveText("That didn't work. Nothing was changed.");
  await expect(page.getByRole('article').filter({ hasText: 'First change' }).getByRole('alert')).toHaveCount(0);
});

test('a changed setting can be put back', async ({ page }) => {
  await page.goto('/#/undo');
  const change = page.getByRole('article').filter({ hasText: 'Notes no longer starts' });
  await change.getByRole('button', { name: 'Undo' }).click();
  await expect(change).toContainText('Undone.');
  await expect(page.getByRole('status')).toHaveText('The setting is back to what it was.');
});

async function deepScan(page: import('@playwright/test').Page) {
  await page.goto('/#/clean');
  await page.getByRole('button', { name: 'Start deep scan' }).click();
  await expect(page.getByRole('button', { name: 'Apply selected' })).toBeVisible();
}

test('a deep scan ticks only what is harmless', async ({ page }) => {
  await deepScan(page);
  await expect(page.getByRole('checkbox', { name: 'Temporary files' })).toBeChecked();
  await expect(page.getByRole('checkbox', { name: 'Cookies, Chrome' })).not.toBeChecked();
  await expect(page.getByRole('checkbox', { name: 'Empty the recycle bin' })).not.toBeChecked();
  await expect(page.getByRole('checkbox', { name: 'Stop Teams from starting with Windows' })).not.toBeChecked();
  await expect(page.getByRole('checkbox', { name: 'Your firewall is off' })).toBeChecked();
  await expect(page.getByRole('checkbox', { name: 'Make a restore point first' })).toBeChecked();
  await expect(page.getByRole('checkbox', { name: 'Clear what Windows updates left behind' })).not.toBeChecked();
  await expect(page.getByRole('checkbox', { name: "Check Windows' own files" })).not.toBeChecked();
  await expect(page.getByRole('checkbox', { name: /eicar/ })).not.toBeChecked();
  await expect(page.getByRole('checkbox', { name: /OldToolkit/ })).not.toBeChecked();
  // There is no way back from an app update, so it waits for a tick.
  await expect(page.getByRole('checkbox', { name: 'Update VLC' })).not.toBeChecked();
  // Windows would install the first by itself, and not the optional one.
  await expect(page.getByRole('checkbox', { name: '2026-12 Security Update (KB5000000)' })).toBeChecked();
  await expect(page.getByRole('checkbox', { name: 'Preview of the next fixes (KB5000001)' })).not.toBeChecked();
  await expect(page.getByRole('checkbox', { name: 'Contoso - Display - 31.0.1.1' })).not.toBeChecked();
  await expect(page.getByRole('main')).toContainText('Only Windows Update can install a new version of Windows.');
  await expect(page.getByRole('region', { name: 'Needs you' }).getByRole('checkbox')).toHaveCount(0);
});

test('a deep clean fixes what was found and updates only the ticked apps', async ({ page }) => {
  await deepScan(page);
  await expect(page.getByRole('group', { name: 'Your choice' })).toContainText('1 fix,');
  await expect(page.getByRole('group', { name: 'Your choice' })).toContainText('1 update');
  await page.getByRole('checkbox', { name: 'Update VLC' }).check();
  await expect(page.getByRole('group', { name: 'Your choice' })).toContainText('2 updates');
  await page.getByRole('checkbox', { name: "Check Windows' own files" }).check();
  await page.getByRole('checkbox', { name: /eicar/ }).check();
  await expect(page.getByRole('group', { name: 'Your choice' })).toContainText('1 file to quarantine');
  await page.getByRole('button', { name: 'Apply selected' }).click();
  const steps = page.getByRole('list', { name: 'Steps' });
  await expect(steps).toContainText('Restore point');
  await expect(steps).toContainText('1 fixed');
  await expect(steps).toContainText('Windows updates');
  await expect(steps).toContainText('1 updated');
  await expect(steps).toContainText('1 file moved to quarantine');
  await expect(page.getByRole('list', { name: 'Restart to finish' })).toContainText('KB5000000');
  await expect(page.getByRole('list', { name: 'Found along the way' })).toContainText('all as they should be');
  await page.getByRole('button', { name: 'Undo all' }).click();
  await expect(page.getByRole('status').filter({ hasText: 'put back' })).toContainText('1 setting is as before.');
});

test('a deep clean does what was ticked and can undo it all', async ({ page }) => {
  await deepScan(page);
  await page.getByRole('button', { name: 'Apply selected' }).click();
  const steps = page.getByRole('list', { name: 'Steps' });
  await expect(page.getByRole('heading', { name: '2.7 GB cleared' })).toBeVisible();
  await expect(steps).toContainText('Junk files');
  await expect(steps).not.toContainText('Start-up items');
  await expect(steps).not.toContainText('Recycle bin');
  await page.getByRole('button', { name: 'Undo all' }).click();
  await expect(page.getByRole('status').filter({ hasText: 'put back' })).toContainText('1,207 files put back.');
});

test('a deep clean only empties the recycle bin after a second click', async ({ page }) => {
  await deepScan(page);
  await page.getByRole('checkbox', { name: 'Empty the recycle bin' }).check();
  await page.getByRole('button', { name: 'Apply selected' }).click();
  await expect(page.getByRole('main')).toContainText('deleted for good');
  await page.getByRole('button', { name: 'Back' }).click();
  await expect(page.getByRole('checkbox', { name: 'Empty the recycle bin' })).toBeChecked();
  await page.getByRole('button', { name: 'Apply selected' }).click();
  await page.getByRole('button', { name: 'Apply and empty the bin' }).click();
  await expect(page.getByRole('list', { name: 'Steps' })).toContainText('212 files, 1.4 GB deleted');
});

test('a stopped scan says it is not everything', async ({ page }) => {
  await page.goto('/#/clean');
  await page.getByRole('button', { name: 'Start deep scan' }).click();
  await page.getByRole('button', { name: 'Stop' }).click();
  await expect(page.getByRole('main')).toContainText("This isn't everything");
});

test('saved ticks come back, but never for what cannot be undone', async ({ page }) => {
  await deepScan(page);
  await page.getByRole('checkbox', { name: 'Stop Teams from starting with Windows' }).check();
  await page.getByRole('checkbox', { name: 'Empty the recycle bin' }).check();
  await page.getByRole('button', { name: 'Save for later' }).click();
  await expect(page.getByRole('group', { name: 'Your choice' })).toContainText('Saved.');
  await page.getByRole('button', { name: 'Scan again' }).click();
  await expect(page.getByRole('main')).toContainText('Your choices from');
  await expect(page.getByRole('checkbox', { name: 'Stop Teams from starting with Windows' })).toBeChecked();
  await expect(page.getByRole('checkbox', { name: 'Empty the recycle bin' })).not.toBeChecked();
});

test('the extension is described without claiming that it protects', async ({ page }) => {
  await page.goto('/#/protect');
  const card = page.getByRole('region', { name: 'Scam and phishing extension' });
  await expect(card).toContainText('in no browser store yet');
  await expect(card).toContainText("Hüter can't tell whether it is in one of your browsers.");
  await expect(card).toContainText('gives no protection');
  await card.getByRole('button', { name: 'Read how to try it' }).click();
  await expect(card.getByRole('alert')).toHaveCount(0);

  await page.goto('/');
  await expect(page.getByRole('listitem').filter({ hasText: /^Scam and phishing extension/ })).toContainText('Not in stores yet');
});

test('browser extensions are listed with what they can reach, and nothing unread is hidden', async ({ page }) => {
  await page.goto('/#/protect');
  const card = page.getByRole('region', { name: 'Browser extensions' });
  const list = card.getByRole('list', { name: 'Installed extensions' });
  await expect(list.getByRole('listitem').filter({ hasText: 'Coupon Finder' })).toContainText('Can read and change every website');
  await expect(list.getByRole('listitem').filter({ hasText: "Name couldn't be read" })).toContainText("Couldn't tell if it is on");
  await expect(list.getByRole('listitem').filter({ hasText: 'Page Notes' })).toContainText('Off.');
  await expect(card).toContainText("Edge, Profile 1: couldn't be read");
  await expect(card).not.toContainText(/risky|safe\b|dangerous/i);
});

test('the offline scan restarts the PC only after a second click', async ({ page }) => {
  await page.goto('/#/protect');
  await page.getByRole('button', { name: 'Scan before Windows starts' }).click();
  await expect(page.getByText('Save your work first.')).toBeVisible();
  await expect(page.getByText('Windows accepted the request.')).toBeHidden();
  await page.getByRole('button', { name: 'Restart and scan' }).click();
  await expect(page.getByText('Windows accepted the request.')).toBeVisible();
});

/**
 * Stands in for the app on a PC where no restore point can be made: applying with it ticked changes
 * nothing and says so. Every apply is written down, as each is a request to change the PC.
 */
async function withoutSystemProtection(page: import('@playwright/test').Page) {
  await page.addInitScript(() => {
    type Choice = { key: string; ticked: boolean };
    const applied: Choice[][] = [];
    const item = (key: string, step: string, group: string, title: string) => ({
      key,
      step,
      fix: { id: key, params: null, group, risk: 'low', undo: 'none', needs: { admin: false, restart: false, apps_closed: false }, bytes: null },
      text: { id: key, params: {} },
      browser: null,
      count: 1,
      bytes: 0,
      blocked: null,
      settings: null,
      ticked: true,
      differing: [],
      words: { title, means: '', consequence: null, action: null, technical: null },
    });
    const report = {
      at: '2026-12-23T10:00:00Z',
      rows: [{ step: 'fixes', state: { state: 'done' }, done: 3, total: 3, seconds_left: null, count: 3, bytes: 0 }],
      count: 3,
      bytes: 0,
      left_alone: 0,
      stopped: false,
      score_before: 49,
      score_after: 49,
      batches: [],
      changes: [],
      failed: [{ title: 'Make a restore point first', reason: 'It couldn’t be made, and you chose to go on without one.' }],
      after_restart: [],
      notes: [],
      left: { to_fix_before: 4, to_fix_after: 1, unread: 0, urgent: ['Virus definitions were never updated'], cap: 49 },
    };
    Object.assign(window, {
      applied,
      isTauri: true,
      __TAURI_INTERNALS__: {
        // The title bar asks which window it is in.
        metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
        transformCallback: () => 0,
        unregisterCallback: () => {},
        invoke: async (command: string, args: { choices: Choice[] }) => {
          if (command === 'deep_report') return null;
          if (command === 'deep_keep_going') return null;
          if (command === 'deep_find') {
            return {
              items: [
                item('upkeep/restore-point', 'restore-point', 'settings', 'Make a restore point first'),
                item('fix/checkup.advertising-id', 'fixes', 'settings', 'Apps can recognise you for ads'),
              ],
              incomplete: false,
              saved_at: null,
              restore_point: null,
              restart_pending: false,
              updates_held: null,
              updates_left: [],
              not_checked: 0,
            };
          }
          if (command === 'deep_apply') {
            applied.push(args.choices);
            const wanted = args.choices.some((choice) => choice.key === 'upkeep/restore-point' && choice.ticked);
            return wanted
              ? { outcome: 'no-restore-point', reason: 'System Protection is off for the Windows drive.' }
              : { outcome: 'finished', report };
          }
          if (command.startsWith('plugin:')) return false;
          throw `This stand-in doesn't know ${command}.`;
        },
      },
    });
  });
  await deepScan(page);
}

test('without a restore point nothing more happens until the person chooses', async ({ page }) => {
  await withoutSystemProtection(page);
  const applied = () =>
    page.evaluate(() => (window as unknown as { applied: { key: string; ticked: boolean }[][] }).applied);
  const main = page.getByRole('main');
  const question = page.getByRole('region', { name: 'There is no restore point' });
  const restorePoint = page.getByRole('checkbox', { name: 'Make a restore point first' });

  await page.getByRole('button', { name: 'Apply selected' }).click();
  await expect(question).toContainText('Hüter stopped before changing anything.');
  await expect(question.getByRole('alert')).toHaveText('System Protection is off for the Windows drive.');
  await expect(question).toBeFocused();
  expect(await applied()).toHaveLength(1);

  // Stopping asks for nothing, and the ticks are as they were.
  await question.getByRole('button', { name: 'Stop, change nothing' }).click();
  await expect(restorePoint).toBeChecked();
  expect(await applied()).toHaveLength(1);

  await page.getByRole('button', { name: 'Apply selected' }).click();
  await question.getByRole('button', { name: 'Continue without a restore point' }).click();
  await expect(main).toContainText('Deep Clean finished');
  const [, , goingOn] = await applied();
  expect(goingOn).toEqual([
    { key: 'upkeep/restore-point', ticked: false, differing: [] },
    { key: 'fix/checkup.advertising-id', ticked: true, differing: [] },
  ]);
  await expect(page.getByRole('list', { name: 'Didn\'t work' })).toContainText('you chose to go on without one');

  // The score stayed, and the report says why and what did change.
  await expect(main).toContainText('Health score: 49 before, 49 after.');
  await expect(main).toContainText('Things that need fixing: 4 before, 1 after.');
  await expect(main).toContainText(
    "The score can't go above 49 while something is urgent. Still urgent: Virus definitions were never updated.",
  );
});

test('added root certificates are listed as facts, and an unread store is said', async ({ page }) => {
  await page.goto('/#/protect');
  const card = page.getByRole('region', { name: 'Trusted root certificates' });
  const list = card.getByRole('list', { name: 'Added or not recognised certificates' });
  const filter = list.getByRole('listitem').filter({ hasText: 'Example Web Filter Root' });
  await expect(filter).toContainText('This PC, Your account');
  await expect(filter).toContainText('3F9A0C6E');
  await expect(list.getByRole('listitem').filter({ hasText: "Name couldn't be read" })).toContainText("Expiry couldn't be read.");
  await expect(card).toContainText('Your organisation: not read in full');
  await expect(card).toContainText('added to this PC or are not recognised by Hüter');
  await expect(card).not.toContainText(/malicious|dangerous|risky/i);
  await card.getByRole('button', { name: 'Check the list again' }).click();
  await expect(filter).toBeVisible();
});

test('crashes are counted on This PC', async ({ page }) => {
  await page.goto('/#/clean/this-pc');
  const card = page.getByRole('region', { name: 'Crashes in the last 30 days' });
  await expect(card).toContainText('Blue screens: 2');
  await expect(card).toContainText('one possible cause');
});
