// A made-up PC for looking at the screens in a browser. The app never loads
// this file. Nothing here touches a real file.
import type { Roots } from '../bindings/certificates/Roots';
import type { Installed } from '../bindings/extensions/Installed';
import type { DeepItemView } from '../bindings/deep/DeepItemView';
import type { DeepProgress } from '../bindings/deep/DeepProgress';
import type { DeepReport } from '../bindings/deep/DeepReport';
import type { DeepRow } from '../bindings/deep/DeepRow';
import type { DeepStep } from '../bindings/deep/DeepStep';
import type { PlainWords } from '../bindings/PlainWords';
import type { Change } from '../bindings/pc/Change';
import type { DriveCard } from '../bindings/pc/DriveCard';
import type { DuplicateSet } from '../bindings/pc/DuplicateSet';
import type { InstalledApp } from '../bindings/pc/InstalledApp';
import type { JunkFound } from '../bindings/pc/JunkFound';
import type { JunkGroupView } from '../bindings/pc/JunkGroupView';
import type { LargeFile } from '../bindings/pc/LargeFile';
import type { LeftoversFound } from '../bindings/pc/LeftoversFound';
import type { MapFolder } from '../bindings/pc/MapFolder';
import type { MovedView } from '../bindings/pc/MovedView';
import type { SpeedRun } from '../bindings/pc/SpeedRun';
import type { SpeedView } from '../bindings/pc/SpeedView';
import type { Startup } from '../bindings/pc/Startup';
import type { PcApi, Report } from './api';

const MB = 1024 ** 2;
const GB = 1024 ** 3;
const HOME = 'C:\\Users\\sam';

let stopped = false;

/** Starts a new job. Says whether the person has pressed Stop since. */
export function stopSignal(): () => boolean {
  stopped = false;
  return () => stopped;
}

/** Takes a moment, so that the progress can be seen. */
async function work(report: Report, files: number, bytes: number, known: boolean) {
  stopped = false;
  const steps = 8;
  for (let step = 1; step <= steps && !stopped; step += 1) {
    await new Promise((done) => setTimeout(done, 60));
    report({
      files: Math.round((files * step) / steps),
      bytes: Math.round((bytes * step) / steps),
      total_files: known ? files : null,
      total_bytes: known ? bytes : null,
    });
  }
}

const words = (title: string, means: string): PlainWords => ({
  title,
  means,
  label: null,
  short: null,
  will_do: null,
  button: null,
});

function group(
  rule: string,
  title: string,
  means: string,
  folder: string,
  items: number,
  bytes: number,
  more: Partial<JunkGroupView> = {},
): JunkGroupView {
  const browser = more.browser;
  return {
    key: browser ? `${rule}:${browser.browser}:${browser.name}` : rule,
    rule,
    words: words(title, means),
    folder,
    items,
    bytes,
    browser: null,
    pre_ticked: false,
    needs_admin: false,
    caution: null,
    blocked: null,
    unreadable_folders: 0,
    ...more,
  };
}

const chrome = { browser: 'chrome', name: 'Default' } as const;
const edge = { browser: 'edge', name: 'Default' } as const;
const CHROME = `${HOME}\\AppData\\Local\\Google\\Chrome\\User Data\\Default`;
const EDGE = `${HOME}\\AppData\\Local\\Microsoft\\Edge\\User Data\\Default`;

const junk: JunkFound = {
  groups: [
    group('user-temp', 'Temporary files', "Files that apps left behind and haven't touched for a week.", `${HOME}\\AppData\\Local\\Temp`, 1204, 2.3 * GB, { pre_ticked: true }),
    group('app-crash-dumps', 'App crash records', 'Snapshots of apps that crashed. They only help if someone is looking into a crash for you.', `${HOME}\\AppData\\Local\\CrashDumps`, 3, 412 * MB, { pre_ticked: true, caution: 'helps-diagnose-crashes' }),
    group('thumbnails', 'Picture previews', 'Small previews of your pictures and videos. The originals stay. Folders open more slowly until Windows has made them again.', `${HOME}\\AppData\\Local\\Microsoft\\Windows\\Explorer`, 14, 96 * MB, { caution: 'slower-at-first' }),
    group('browser-cache', 'Saved website files', 'Pictures and pages kept so that websites open faster. You stay signed in. Sites load more slowly the first time.', `${CHROME}\\Cache`, 2310, 860 * MB, { browser: chrome, caution: 'slower-at-first' }),
    group('browser-cookies', 'Cookies', 'Signs you out of every website in this browser. Saved passwords stay.', `${CHROME}\\Network`, 1, 4 * MB, { browser: chrome, caution: 'signs-you-out' }),
    group('browser-history', 'Browsing history', 'The list of sites you visited, and the suggestions made from it. Bookmarks and passwords stay.', CHROME, 1, 9 * MB, { browser: chrome, caution: 'loses-browsing-record' }),
    group('browser-cache', 'Saved website files', 'Pictures and pages kept so that websites open faster. You stay signed in. Sites load more slowly the first time.', `${EDGE}\\Cache`, 640, 210 * MB, { browser: edge, caution: 'slower-at-first', blocked: { why: 'browser-running' } }),
  ],
  recycle_bin: { items: 37, bytes: 1.4 * GB },
};

const large: LargeFile[] = [
  [`${HOME}\\Videos\\Holiday 2024\\GX010042.MP4`, 11.8 * GB, true],
  [`${HOME}\\Downloads\\ubuntu-26.04-desktop-amd64.iso`, 6.1 * GB, true],
  ['C:\\Windows\\MEMORY.DMP', 3.9 * GB, false],
  [`${HOME}\\Documents\\Backup of old laptop.zip`, 2.7 * GB, true],
  [`${HOME}\\Pictures\\Photos 2019.zip`, 1.2 * GB, true],
].map(([path, bytes, can_be_picked]) => ({
  path: path as string,
  bytes: bytes as number,
  bytes_on_disk: bytes as number,
  can_be_picked: can_be_picked as boolean,
}));

const copies = (bytes_each: number, ...paths: string[]): DuplicateSet => ({
  bytes_each,
  copies: paths.map((path, index) => ({ path, modified: 1_760_000_000 + index * 86_400, likely_original: index === 0 })),
});

const duplicates: DuplicateSet[] = [
  copies(1.2 * GB, `${HOME}\\Pictures\\Photos 2019.zip`, `${HOME}\\Downloads\\Photos 2019.zip`),
  copies(48 * MB, `${HOME}\\Pictures\\2023\\IMG_2204.HEIC`, `${HOME}\\Desktop\\IMG_2204.HEIC`, `${HOME}\\Desktop\\new folder\\IMG_2204 (1).HEIC`),
];

const folder = (name: string, bytes: number, folders: MapFolder[] = []): MapFolder => ({
  name,
  bytes,
  files: Math.round(bytes / (3 * MB)),
  folders,
  unreadable_folders: 0,
});

const map: MapFolder[] = [
  {
    ...folder('C:\\', 214 * GB, [
      folder('Users', 121 * GB, [folder('sam', 118 * GB, [folder('Videos', 61 * GB), folder('Pictures', 24 * GB), folder('AppData', 19 * GB)])]),
      folder('Program Files', 48 * GB, [folder('Games', 31 * GB), folder('Office', 6 * GB)]),
      folder('Windows', 37 * GB, [folder('WinSxS', 12 * GB), folder('System32', 9 * GB)]),
    ]),
    unreadable_folders: 3,
  },
];

const installed = (name: string, publisher: string | null, version: string, megabytes: number | null, more: Partial<InstalledApp> = {}): InstalledApp => ({
  id: `pc/${name}`,
  name,
  version,
  publisher,
  bytes: megabytes === null ? null : megabytes * MB,
  installed_on: '2026-03-14',
  for_everyone: true,
  can_uninstall: true,
  ...more,
});

let apps: InstalledApp[] = [
  installed('Audio Driver', 'Sound Chips Ltd.', '6.0.9', null, { can_uninstall: false }),
  installed('Harbour Tycoon', 'Small Boat Games', '2.4', 31_200, { installed_on: '2025-08-02' }),
  installed('Old Photo Studio', 'Lightbox Software GmbH', '11.2', 1840, { installed_on: '2022-01-19', for_everyone: false }),
  installed('Text Editor', 'Open Editors', '8.7.1', 14),
];

let uninstalling: InstalledApp | undefined;
let uninstallerIsOpen = 0;

const leftovers: LeftoversFound = {
  app: 'Old Photo Studio',
  items: [
    { kind: 'folder', path: `${HOME}\\AppData\\Local\\Programs\\Old Photo Studio`, items: 12, bytes: 38 * MB },
    { kind: 'folder', path: `${HOME}\\AppData\\Roaming\\Lightbox Software\\Old Photo Studio`, items: 204, bytes: 512 * MB },
    { kind: 'shortcut', path: `${HOME}\\Desktop\\Old Photo Studio.lnk`, items: 1, bytes: 0 },
    { kind: 'key', path: 'HKEY_CURRENT_USER\\Software\\Lightbox Software\\Old Photo Studio', items: 41, bytes: 0 },
  ],
  stays: [{ path: 'C:\\ProgramData\\Lightbox Software\\Old Photo Studio', reason: 'it needs administrator rights' }],
};

/** Warmer in summer, with a bit of up and down. */
const warmth = (index: number) => Math.round(39 + 6 * Math.sin(index / 9) + ((index * 7) % 5) - 2);

const drives: DriveCard[] = [
  {
    name: 'Fast Disk Pro 1TB',
    kind: 'nvme-ssd',
    bytes: 1_000_204_886_016,
    health: 'good',
    temperature: 41,
    wear: { used: 4, spare: 100, spare_limit: 10, media_errors: 0, hours_on: 6214, written_bytes: 21.4 * 1024 * GB },
    trim: true,
    volumes: [{ name: 'C:', bytes: 930 * GB, free: 212 * GB, encrypted: true, needs_repair: false }],
    history: Array.from({ length: 60 }, (_, index) => ({
      at: new Date(Date.UTC(2026, 9, 20 + index, 9)).toISOString(),
      health: 'good',
      temperature: warmth(index),
      used: 4,
    })),
  },
  {
    name: 'Old Reliable 2TB',
    kind: 'hard-disk',
    bytes: 2_000_398_934_016,
    health: 'watch',
    temperature: null,
    wear: null,
    trim: null,
    volumes: [{ name: 'D:', bytes: 1863 * GB, free: 740 * GB, encrypted: false, needs_repair: true }],
    history: [],
  },
  {
    name: 'USB Stick',
    kind: 'usb',
    bytes: 64 * GB,
    health: 'not-shared',
    temperature: null,
    wear: null,
    trim: null,
    volumes: [{ name: 'E:', bytes: 59 * GB, free: 51 * GB, encrypted: null, needs_repair: false }],
    history: [],
  },
];

let startup: Startup = {
  last_start_ms: 41_000,
  not_measured: null,
  items: [
    { source: 'user-run', name: 'Teams', command: `"${HOME}\\AppData\\Local\\Teams\\Teams.exe" --background`, enabled: true, needs_admin: false, slowed_by_ms: 8200 },
    { source: 'user-run', name: 'Spotify', command: `${HOME}\\AppData\\Roaming\\Spotify\\Spotify.exe --autostart`, enabled: true, needs_admin: false, slowed_by_ms: 3100 },
    { source: 'user-folder', name: 'Notes.lnk', command: `${HOME}\\AppData\\Roaming\\Microsoft\\Windows\\Start Menu\\Programs\\Startup\\Notes.lnk`, enabled: false, needs_admin: false, slowed_by_ms: null },
    { source: 'pc-run', name: 'SecurityHealth', command: 'C:\\Windows\\System32\\SecurityHealthSystray.exe', enabled: true, needs_admin: true, slowed_by_ms: null },
  ],
};

const run = (at: string, factor: number): SpeedRun => ({
  at,
  cpu: { one_core: 82_600 * factor, all_cores: 610_000 * factor, lost_when_hot: 6 },
  memory: { read_gb_per_s: 24.1 * factor, delay_ns: 84 / factor },
  disks: [{ volume: 'C:', read_mb_per_s: 3400 * factor, write_mb_per_s: 2100 * factor, random_reads_per_s: 14_200 * factor, random_writes_per_s: 38_000 * factor }],
});

let speed: SpeedView = {
  runs: [run('2026-10-02T09:12:00Z', 1.02), run('2026-11-14T18:40:00Z', 0.99), run('2026-12-20T20:05:00Z', 1)],
  slower: [],
  not_tested: [],
};

let changes: Change[] = [
  {
    id: '0000694a1c300000',
    words: words('Cleaned up junk', 'Files moved out of the way: 1,198.'),
    held: { batch: '0000694a1c300000', files: 1198, bytes: 2.1 * GB, until: '2026-12-27T20:10:00Z' },
    at: '2026-12-20T20:10:00Z',
    can_undo: true,
    undone: false,
  },
  {
    id: 'a1',
    words: words('Notes no longer starts with Windows', 'The app itself is still there and works as before.'),
    held: null,
    at: '2026-12-18T08:30:00Z',
    can_undo: true,
    undone: false,
  },
];

/** For the sample of the one-click fixes. */
export function addSampleChange(words: PlainWords): Change {
  const change: Change = {
    id: `sample-${changes.length}`,
    words,
    held: null,
    at: '2026-12-22T12:00:00Z',
    can_undo: true,
    undone: false,
  };
  changes = [change, ...changes];
  return change;
}

function hold(title: string, files: number, bytes: number): MovedView {
  const batch = (0x694b_0000 + changes.length).toString(16).padStart(16, '0');
  const now = Date.now();
  changes = [
    {
      id: batch,
      words: words(title, `Files moved out of the way: ${files}.`),
      held: { batch, files, bytes, until: new Date(now + 7 * 86_400_000).toISOString() },
      at: new Date(now).toISOString(),
      can_undo: true,
      undone: false,
    },
    ...changes,
  ];
  return { batch, files, bytes, stopped: false, left_alone: 0, examples: [] };
}

let deepStopped = false;
let deepSkipped = false;
let deepPaused = false;
let deepSaved: Map<string, boolean> | null = null;
let deepLast: DeepReport | null = null;

function deepItem(
  key: string,
  step: DeepStep,
  group: DeepItemView['fix']['group'],
  text: PlainWords,
  count: number,
  bytes: number,
  more: Partial<DeepItemView> = {},
): DeepItemView {
  const ticked = group === 'cleanup';
  return {
    key,
    step,
    fix: {
      id: `fix.deep.${step}`,
      params: null,
      group,
      risk: ticked ? 'low' : 'medium',
      undo: 'limited',
      needs: { admin: false, restart: false, apps_closed: false },
      bytes: null,
    },
    text: { id: key, params: {} },
    words: text,
    browser: null,
    count,
    bytes,
    blocked: null,
    settings: null,
    ticked,
    differing: [],
    ...more,
  };
}

function deepItems(): DeepItemView[] {
  const bin = deepItem(
    'recycle-bin',
    'recycle-bin',
    'cleanup',
    words('Empty the recycle bin', "These are files you already threw away. Windows can't bring them back."),
    212,
    1.4 * GB,
    { ticked: false },
  );
  bin.fix = { ...bin.fix, risk: 'high', undo: 'none' };
  const fromJunk = junk.groups.map((found) =>
    deepItem(
      `${found.browser ? 'browser' : 'junk'}/${found.key}`,
      found.browser ? 'browser-data' : 'junk',
      'cleanup',
      found.words,
      found.items,
      found.bytes,
      { browser: found.browser, blocked: found.blocked, ticked: found.pre_ticked && found.blocked === null },
    ),
  );
  const startup = deepItem(
    'startup/UserRun/Teams',
    'startup',
    'startup-and-apps',
    words('Stop Teams from starting with Windows', 'Windows measured that it slows the start.'),
    1,
    0,
  );
  const firewall = deepItem(
    'fix/checkup.firewall',
    'fixes',
    'settings',
    { ...words('Your firewall is off', 'Other devices on the network can reach this PC.'), will_do: 'Hüter turns it on.' },
    1,
    0,
  );
  firewall.fix = { ...firewall.fix, id: 'firewall.turn-on', risk: 'low', undo: 'full' };
  firewall.ticked = true;
  const player = deepItem(
    'update/VideoLAN.VLC',
    'updates',
    'updates',
    words('Update VLC', 'From 3.0.20 to 3.0.21. Updates often close holes that attackers already use. Close the app first.'),
    1,
    0,
  );
  player.fix = { ...player.fix, id: 'app.update', risk: 'low', undo: 'none' };
  player.ticked = false;
  const windowsUpdate = (id: string, title: string, bytes: number, ticked: boolean): DeepItemView => {
    const item = deepItem(
      `windows-update/${id}`,
      'windows-updates',
      'updates',
      words(title, "From Windows Update. Hüter can't undo it."),
      1,
      bytes,
    );
    item.fix = { ...item.fix, id: 'windows.install-update', risk: 'medium', undo: 'none' };
    item.fix.needs = { ...item.fix.needs, admin: true };
    item.ticked = ticked;
    return item;
  };
  const security = windowsUpdate('sample-security', '2026-12 Security Update (KB5000000)', 734_000_000, true);
  security.fix.needs = { ...security.fix.needs, restart: true };
  const preview = windowsUpdate('sample-preview', 'Preview of the next fixes (KB5000001)', 210_000_000, false);
  const driver = windowsUpdate('sample-driver', 'Contoso - Display - 31.0.1.1', 96_000_000, false);
  driver.key = 'driver/sample-driver';
  driver.step = 'drivers';
  driver.words = words(driver.words.title, "A driver from Windows Update. Hüter can't undo it.");
  driver.fix = { ...driver.fix, id: 'windows.install-driver' };
  const upkeep = (
    key: string,
    step: DeepStep,
    id: string,
    title: string,
    means: string,
    ticked: boolean,
  ): DeepItemView => {
    const item = deepItem(`upkeep/${key}`, step, 'cleanup', words(title, means), 1, 0);
    item.fix = { ...item.fix, id, risk: 'low', undo: 'none', needs: { ...item.fix.needs, admin: true } };
    item.ticked = ticked;
    return item;
  };
  const restorePoint = upkeep(
    'restore-point',
    'restore-point',
    'windows.make-restore-point',
    'Make a restore point first',
    "It doesn't bring back deleted files or undo app updates.",
    true,
  );
  const components = upkeep(
    'components',
    'windows',
    'windows.clean-components',
    'Clear what Windows updates left behind',
    'A recent update may no longer be removable.',
    false,
  );
  const fileCheck = upkeep(
    'files',
    'windows-files',
    'windows.check-files',
    "Check Windows' own files",
    'Windows replaces damaged system files. It can take an hour.',
    false,
  );
  const threat = deepItem(
    'threat/C:\\Users\\Sam\\Downloads\\eicar.com.txt',
    'threats',
    'quarantine',
    words(
      'C:\\Users\\Sam\\Downloads\\eicar.com.txt',
      'A harmless file made to test antivirus programs.',
    ),
    1,
    0,
  );
  threat.fix = { ...threat.fix, id: 'scan.quarantine', risk: 'low', undo: 'full' };
  threat.ticked = false;
  const leftover = deepItem(
    'leftover/C:\\Users\\Sam\\AppData\\Local\\OldToolkit',
    'leftovers',
    'cleanup',
    words('C:\\Users\\Sam\\AppData\\Local\\OldToolkit', 'Program libraries that nothing seems to use.'),
    12,
    48_000_000,
  );
  leftover.fix = { ...leftover.fix, id: 'clean.leftover-folder', risk: 'medium', undo: 'limited' };
  leftover.ticked = false;
  const needsYou = deepItem(
    'health/checkup.windows-update',
    'health',
    'needs-you',
    { ...words('Windows has updates waiting', 'They close known holes.'), button: 'Open Windows Update' },
    1,
    0,
    { settings: 'checkup.windows-update' },
  );
  return [threat, restorePoint, firewall, startup, ...fromJunk, bin, leftover, components, fileCheck, player, security, preview, driver, needsYou];
}

const ALL_STEPS: DeepStep[] = [
  'restore-point',
  'threats',
  'fixes',
  'startup',
  'junk',
  'browser-data',
  'recycle-bin',
  'leftovers',
  'windows',
  'windows-files',
  'updates',
  'windows-updates',
  'drivers',
  'drives',
  'health',
];

/**
 * Plays through the steps, a little at a time: long enough to pause or stop it, and well inside the
 * five seconds the browser tests wait for what comes after.
 */
async function deepRun(
  steps: DeepStep[],
  result: (step: DeepStep) => { count: number; bytes: number },
  tell: (progress: DeepProgress) => void,
): Promise<DeepRow[]> {
  deepStopped = false;
  deepPaused = false;
  const rows: DeepRow[] = steps.map((step) => ({
    step,
    state: { state: 'waiting' },
    done: 0,
    total: null,
    seconds_left: 20,
    count: 0,
    bytes: 0,
  }));
  const show = () =>
    tell({
      rows: rows.map((row) => ({ ...row })),
      seconds_left: rows.reduce((sum, row) => sum + (row.seconds_left ?? 0), 0),
      paused: deepPaused ? 'asked' : null,
    });
  for (const row of rows) {
    if (deepStopped) {
      row.state = { state: 'skipped' };
      row.seconds_left = null;
      continue;
    }
    deepSkipped = false;
    row.state = { state: 'running' };
    for (let tick = 1; tick <= 4 && !deepStopped && !deepSkipped; ) {
      show();
      await new Promise((done) => setTimeout(done, 40));
      if (deepPaused) continue;
      row.done = tick;
      row.total = 4;
      row.seconds_left = 5 * (4 - tick);
      tick += 1;
    }
    const skipped = deepStopped || deepSkipped;
    row.state = { state: skipped ? 'skipped' : 'done' };
    row.seconds_left = null;
    if (!skipped) Object.assign(row, result(row.step));
  }
  show();
  return rows;
}

const extensions: Installed = {
  profiles: 3,
  extensions: [
    { browser: 'Chrome', profile: 'Default', id: 'a'.repeat(32), name: 'Coupon Finder', on: true, every_site: true },
    { browser: 'Chrome', profile: 'Default', id: 'b'.repeat(32), name: null, on: null, every_site: null },
    { browser: 'Firefox', profile: 'x1.default-release', id: 'notes@example', name: 'Page Notes', on: false, every_site: false },
  ],
  unread: [{ browser: 'Edge', profile: 'Profile 1' }],
};

const roots: Roots = {
  windows_own: 46,
  certificates: [
    {
      name: 'Example Web Filter Root',
      issuer: 'Example Web Filter Root',
      expires: '2031-05-04T00:00:00Z',
      thumbprint: '3F9A0C6E5B1D4A7282C0E94F17B6D3A85E2C4F01',
      found: ['This PC', 'Your account'],
    },
    { name: null, issuer: null, expires: null, thumbprint: null, found: ['Group policy for this PC'] },
  ],
  not_read: ['Your organisation'],
};

export const samplePc: PcApi = {
  deepFind: async (report) => {
    const items = deepItems();
    const sum = (step: DeepStep) => ({
      count: items.filter((i) => i.step === step).reduce((all, i) => all + i.count, 0),
      bytes: items.filter((i) => i.step === step).reduce((all, i) => all + i.bytes, 0),
    });
    const rows = await deepRun([...ALL_STEPS], sum, report);
    // What can't be undone has to be ticked again.
    for (const item of items) {
      if (item.fix.undo !== 'none') item.ticked = deepSaved?.get(item.key) ?? item.ticked;
    }
    return {
      items,
      incomplete: rows.some((row) => row.state.state !== 'done'),
      saved_at: deepSaved ? new Date().toISOString() : null,
      restore_point: null,
      restart_pending: false,
      updates_held: null,
      updates_left: ['a new version of Windows'],
      not_checked: 3,
    };
  },
  deepFiles: async (key, from) => {
    const found = deepItems().find((item) => item.key === key);
    if (!found) return [];
    return Array.from({ length: Math.min(100, found.count - from) }, (_, i) => ({
      id: from + i,
      paths: [`${HOME}\\AppData\\Local\\Temp\\file-${from + i + 1}.tmp`],
      bytes: found.bytes / found.count,
    }));
  },
  deepApply: async (choices, report) => {
    const items = deepItems();
    const chosen = choices.flatMap((choice) => {
      const item = items.find((i) => i.key === choice.key);
      if (!item || item.blocked || item.fix.group === 'needs-you') return [];
      const count = choice.ticked ? item.count - choice.differing.length : choice.differing.length;
      // What an update downloads is not space that gets freed.
      const download = item.step === 'windows-updates' || item.step === 'drivers';
      const freed = download ? 0 : (item.bytes / item.count) * count;
      return count > 0 ? [{ item, count, bytes: freed }] : [];
    });
    const sum = (step: DeepStep) => ({
      count: chosen.filter((c) => c.item.step === step).reduce((all, c) => all + c.count, 0),
      bytes: Math.round(chosen.filter((c) => c.item.step === step).reduce((all, c) => all + c.bytes, 0)),
    });
    const steps = ALL_STEPS.filter((step) => step === 'health' || chosen.some((c) => c.item.step === step));
    const rows = await deepRun([...steps], sum, report);
    const bytes = rows.reduce((all, row) => all + row.bytes, 0);
    const moved = rows.filter((row) => row.step === 'junk' || row.step === 'browser-data');
    deepSaved = null;
    deepLast = {
      at: new Date().toISOString(),
      rows,
      count: rows.reduce((all, row) => all + row.count, 0),
      bytes,
      left_alone: 1,
      stopped: deepStopped,
      score_before: 82,
      score_after: deepStopped ? null : 88,
      batches: moved.some((row) => row.count > 0) ? ['00000000694b0001'] : [],
      changes: rows
        .filter((row) => (row.step === 'fixes' || row.step === 'startup') && row.count > 0)
        .map((row) => row.step),
      failed: [],
      after_restart: chosen.filter((c) => c.item.fix.needs.restart).map((c) => c.item.words.title),
      notes: rows.some((row) => row.step === 'windows-files' && row.count > 0)
        ? ["Windows' own files are all as they should be"]
        : [],
      left: deepStopped ? null : { to_fix_before: 2, to_fix_after: 1, unread: 0, urgent: [], cap: 49 },
    };
    return { outcome: 'finished', report: deepLast };
  },
  deepPause: async (paused) => {
    deepPaused = paused;
  },
  deepSkip: async () => {
    deepSkipped = true;
  },
  deepStop: async () => {
    deepStopped = true;
  },
  deepKeepGoing: async () => {},
  deepSave: async (choices) => {
    deepSaved = new Map(choices.map((choice) => [choice.key, choice.ticked]));
  },
  deepForgetSaved: async () => {
    deepSaved = null;
  },
  deepReport: async () => deepLast,
  deepUndoAll: async () => {
    const moved = deepLast?.rows.filter((row) => row.step === 'junk' || row.step === 'browser-data') ?? [];
    const settings = deepLast?.changes.length ?? 0;
    if (deepLast) deepLast = { ...deepLast, batches: [], changes: [] };
    return { files: moved.reduce((all, row) => all + row.count, 0), settings, left: 0 };
  },

  openGuard: async () => {},
  browserExtensions: async () => extensions,
  rootCertificates: async () => roots,
  openSettings: async () => {
    throw 'The sample can’t open Windows settings.';
  },
  stop: async () => {
    stopped = true;
  },

  junkFind: async (report) => {
    await work(report, 4173, 3.9 * GB, false);
    return junk;
  },
  junkFiles: async (key, from) => {
    const found = junk.groups.find((g) => g.key === key);
    if (!found) return [];
    const count = Math.min(100, found.items - from);
    return Array.from({ length: count }, (_, i) => ({
      id: junk.groups.indexOf(found) * 10_000 + from + i,
      paths: [`${found.folder}\\file-${from + i + 1}.tmp`],
      bytes: found.bytes / found.items,
    }));
  },
  junkClean: async (choices, report) => {
    let files = 0;
    let bytes = 0;
    for (const choice of choices) {
      const found = junk.groups.find((g) => g.key === choice.group);
      if (!found) continue;
      const count = choice.ticked ? found.items - choice.differing.length : choice.differing.length;
      files += count;
      bytes += (found.bytes / found.items) * count;
    }
    await work(report, files, bytes, true);
    const moved = hold('Cleaned up junk', files, bytes);
    return {
      ...moved,
      left_alone: 1,
      examples: [{ path: `${HOME}\\AppData\\Local\\Temp\\open.log`, reason: { why: 'in-use' } }],
    };
  },
  recycleBinEmpty: async () => {
    junk.recycle_bin = { items: 0, bytes: 0 };
  },

  places: async () => [
    { id: 'own', folders: ['Desktop', 'Documents', 'Downloads', 'Pictures'].map((name) => `${HOME}\\${name}`) },
    { id: 'C:', folders: ['C:\\'] },
    { id: 'D:', folders: ['D:\\'] },
  ],
  largeFilesFind: async (_, report) => {
    await work(report, 88_412, 90 * GB, false);
    return { files: large, unreadable_folders: 0 };
  },
  largeFilesRemove: async (chosen, report) => {
    const bytes = chosen.reduce((sum, index) => sum + (large[index]?.bytes ?? 0), 0);
    await work(report, chosen.length, bytes, true);
    return hold('Removed big files', chosen.length, bytes);
  },
  duplicatesFind: async (_, report) => {
    await work(report, 902, 14 * GB, true);
    return { sets: duplicates, unreadable_folders: 0, stopped: false };
  },
  duplicatesRemove: async (choices, report) => {
    const files = choices.reduce((sum, choice) => sum + choice.copies.length, 0);
    const bytes = choices.reduce((sum, choice) => sum + (duplicates[choice.set]?.bytes_each ?? 0) * choice.copies.length, 0);
    await work(report, files, bytes, true);
    return hold('Removed duplicate files', files, bytes);
  },
  diskMap: async (_, report) => {
    await work(report, 311_204, 214 * GB, false);
    return map;
  },

  appsInstalled: async () => apps,
  appsUnused: async () => ({
    folders: [
      {
        folder: 'C:\\Users\\sam\\AppData\\Local\\Programs\\OldRecorder',
        bytes: 412_000_000,
        programs: 38,
        newest: Date.UTC(2025, 2, 9) / 1000,
      },
      { folder: 'C:\\Program Files\\Toolbar Helper', bytes: 18_500_000, programs: 4, newest: Date.UTC(2024, 10, 2) / 1000 },
    ],
    not_checked: [],
  }),
  appUninstall: async (id) => {
    uninstalling = apps.find((app) => app.id === id);
    uninstallerIsOpen = 2;
  },
  // The person who clicks through a made-up uninstaller is quick.
  appIsInstalled: async () => {
    uninstallerIsOpen -= 1;
    if (uninstallerIsOpen > 0) return true;
    apps = apps.filter((app) => app !== uninstalling);
    return false;
  },
  appLeftovers: async (report) => {
    await work(report, 216, 550 * MB, false);
    return uninstalling?.name === leftovers.app ? leftovers : { app: uninstalling?.name ?? '', items: [], stays: [] };
  },
  appLeftoversRemove: async (chosen, report) => {
    const items = chosen.map((index) => leftovers.items[index]).filter((item) => item !== undefined);
    const files = items.filter((item) => item.kind !== 'key');
    const count = files.reduce((sum, item) => sum + item.items, 0);
    const bytes = files.reduce((sum, item) => sum + item.bytes, 0);
    await work(report, count, bytes, true);
    return {
      files:
        count > 0
          ? hold('Cleared up after a removed app', count, bytes)
          : { batch: null, files: 0, bytes: 0, stopped: false, left_alone: 0, examples: [] },
      keys: items.length - files.length,
      keys_left: [],
    };
  },

  pcDrives: async () => drives,
  pcCrashes: async () => ({ unexpected_restarts: 3, blue_screens: 2 }),
  pcBattery: async () => ({ health: 87, charge: 64, charging: true, design_mwh: 60_000, full_mwh: 52_400 }),
  pcAbout: async () => ({
    maker: 'Example Computers',
    model: 'Notebook 14',
    mainboard: 'Example Computers NB14-A',
    firmware: '1.18 from 2026-04-02',
    processor: '12-Core Processor 3.8 GHz',
    cores: 12,
    threads: 24,
    memory_bytes: 32 * GB,
    memory_kind: 'DDR5 at 5600 MT/s, 2 modules',
    graphics: ['Integrated Graphics'],
    windows: 'Windows 11 Home',
    windows_version: '25H2, build 26200.7462',
    installed_on: '2025-01-02',
    started_at: '2026-12-21T08:15:00',
  }),
  pcSerialNumber: async () => 'SAMPLE-0001',
  pcDevices: async () => ({
    problems: [{ device: 'Card reader', code: 28, reason: "Its driver isn't installed." }],
    drivers: [
      { devices: ['Fingerprint reader'], provider: 'Touch Sensors Inc.', version: '4.1.0.2', date: '2021-08-19', from_windows: false },
      { devices: ['Sound card', 'Microphone', 'Headphone jack', 'Speakers'], provider: 'Sound Chips Ltd.', version: '6.0.9', date: '2025-02-11', from_windows: false },
      ...Array.from({ length: 84 }, (_, index) => ({
        devices: [`Part ${index + 1}`],
        provider: 'Microsoft',
        version: '10.0.26100.1',
        date: '2006-06-21',
        from_windows: true,
      })),
    ],
  }),

  startupItems: async () => startup,
  startupSwitch: async (source, name, enabled) => {
    startup = {
      ...startup,
      items: startup.items.map((item) => (item.source === source && item.name === name ? { ...item, enabled } : item)),
    };
    return startup;
  },

  speedResults: async () => speed,
  speedTest: async (onPart) => {
    stopped = false;
    for (const part of [{ part: 'processor' }, { part: 'memory' }, { part: 'drive', volume: 'C:' }] as const) {
      onPart(part);
      await new Promise((done) => setTimeout(done, 250));
      if (stopped) throw 'The test was stopped, so there is no result.';
    }
    speed = {
      runs: [...speed.runs, run(new Date().toISOString(), 0.97)],
      slower: [],
      not_tested: [{ volume: 'E:', reason: "Hüter can't confirm that the drive is healthy" }],
    };
    return speed;
  },
  speedForget: async () => {
    speed = { runs: [], slower: [], not_tested: [] };
    return speed;
  },

  changes: async () => ({ changes, missing: null }),
  changeUndo: async (id) => {
    changes = changes.map((change) => (change.id === id ? { ...change, can_undo: false, undone: true } : change));
    return { changes, missing: null };
  },
  heldFiles: async () => [`${HOME}\\AppData\\Local\\Temp\\setup\\one.tmp`, `${HOME}\\AppData\\Local\\Temp\\two.tmp`],
  heldRestore: async (batch) => {
    const held = changes.find((change) => change.id === batch)?.held;
    changes = changes.filter((change) => change.id !== batch);
    return { batch, files: held?.files ?? 0, bytes: held?.bytes ?? 0, stopped: false, left_alone: 0, examples: [] };
  },
  heldDelete: async (batch) => {
    const held = changes.find((change) => change.id === batch)?.held;
    changes = changes.filter((change) => change.id !== batch);
    return held?.bytes ?? 0;
  },
};
