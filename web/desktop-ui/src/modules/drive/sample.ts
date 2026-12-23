/**
 * A pretend drive for looking at the screens in a plain browser. It lives in
 * memory, encrypts nothing, and the title bar says that it is sample data.
 */
import { needsAuthenticator } from '../../lib/encryption/menus';
import type { DriveApi, DriveInfo, Entry, OpenDrive, PluggedIn, TravelApp } from './api';

export const DAY = 86_400;
export const MADE = 1_782_000_000;

const info: DriveInfo = {
  drive_id: '5a0c5a0c5a0c5a0c5a0c5a0c5a0c5a0c',
  name: 'Family papers',
  method: 'password-authenticator',
  cipher: 'xchacha20-poly1305',
  created: MADE,
};

export const RECOVERY = 'SAMPL-E0000-00000-00000-00000-00000-00000-00000';
export const SETUP = 'SAMP LESA MPLE SAMP LESA MPLE SAMP LESA';
/** The only answers the pretend drive accepts. */
export const PASSWORD = 'sample password';
export const CODE = '123456';

const QR = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><rect width="100" height="100" fill="#fff"/><g fill="none" stroke="#000" stroke-width="4"><path d="M12 12h20v20H12zM68 12h20v20H68zM12 68h20v20H12z"/></g><text x="50" y="54" text-anchor="middle" font-family="sans-serif" font-size="13">Sample</text></svg>`;

export const fail = (code: string, text: string) => Promise.reject({ code, text });

export const SAMPLE_STICKS: PluggedIn[] = [
  { path: 'E:\\', label: 'STICK', file_system: 'exFAT', total: 64_000_000_000, free: 57_300_000_000, largest_file: null, read_only: false, vault: info, loose: [] },
  { path: 'F:\\', label: 'HOLIDAY', file_system: 'FAT32', total: 16_000_000_000, free: 11_800_000_000, largest_file: 4_294_967_295, read_only: false, vault: null, loose: [] },
];

export function sampleDrive(): DriveApi {
  const none = new URLSearchParams(location.search).get('sample') === 'empty';
  const entries: Entry[] = [
    { path: 'Insurance.pdf', folder: false, size: 1_840_000, modified: MADE },
    { path: 'Passport scans/Ada.jpg', folder: false, size: 3_120_000, modified: MADE - DAY },
    { path: 'Passport scans/Sam.jpg', folder: false, size: 2_980_000, modified: MADE - DAY },
    { path: 'Tax 2025.zip', folder: false, size: 48_600_000, modified: MADE - 3 * DAY },
  ];
  let loose = new URLSearchParams(location.search).has('loose') ? ['Holiday photos', 'notes.txt'] : [];
  const sticks = () => SAMPLE_STICKS.map((stick) => (stick.path === 'E:\\' ? { ...stick, loose } : stick));
  let open: OpenDrive | null = null;
  const swapped = new URLSearchParams(location.search).has('swapped-app');
  const travelApps = new Map<string, TravelApp>([['E:\\', swapped ? 'different' : 'none']]);

  const opened = (now: DriveInfo, folder: string, list: Entry[]): OpenDrive => ({
    info: now,
    folder,
    read_only: false,
    trusted_pc: true,
    repairs: [],
    entries: list,
  });

  return {
    list: async () => (none ? [] : sticks()),
    travelApp: async (folder) => travelApps.get(folder) ?? 'none',
    putTravelApp: async (folder) => {
      travelApps.set(folder, 'same');
    },
    loose: async () => (open?.folder === 'E:\\' ? loose : []),
    moveIn: async () => {
      const moved = loose.length;
      open?.entries.push(...loose.map((path) => ({ path, folder: !path.includes('.'), size: 24_000, modified: MADE })));
      loose = [];
      return { added: moved, bytes: 24_000 * moved, originals_deleted: moved, skipped: [] };
    },
    pickFolder: async () => ({ path: 'C:\\Users\\Sample\\Documents', vault: null }),
    strength: async (password) => {
      const score = Math.min(4, Math.floor(password.length / 4));
      return {
        score,
        good_enough: score >= 3,
        seconds_to_guess: 10 ** password.length,
        tip: score >= 3 ? null : 'Add another word or two.',
      };
    },
    setupStart: async () => ({ qr_svg: QR, setup_key: SETUP }),
    setupConfirm: (code) =>
      code.replaceAll(' ', '') === CODE
        ? Promise.resolve()
        : fail('code-wrong', "That code isn't right. Check that the phone's clock is set automatically."),
    makeKey: async () => ({ file: 'C:\\Users\\Sample\\huter-drive-key.txt', public_key: 'age1pq1sample' }),
    create: async ({ folder, name, method, cipher }) => {
      open = opened({ ...info, name, method, cipher }, folder, []);
      return { drive: open, recovery_code: RECOVERY, setup_key: needsAuthenticator(method) ? SETUP : null };
    },
    isTrusted: async () => !new URLSearchParams(location.search).has('new-pc'),
    unlock: async ({ folder, password, code, setup_key, recovery_code }) => {
      if (!recovery_code && password !== PASSWORD) {
        return fail('wrong-secret', "That password or key doesn't open this drive.");
      }
      if (!recovery_code && !setup_key && code !== CODE) return fail('code-wrong', "That code isn't right.");
      open = opened(info, folder, entries);
      return open;
    },
    current: async () => open && { ...open, entries: [...open.entries] },
    lock: async () => {
      open = null;
    },
    add: async (_folder, deleteOriginals) => {
      open?.entries.push({ path: 'Sample letter.docx', folder: false, size: 24_000, modified: MADE });
      return { added: 1, bytes: 24_000, originals_deleted: deleteOriginals ? 1 : 0, skipped: [] };
    },
    copyOut: async () => 1,
    remove: async (path) => {
      if (open) open.entries = open.entries.filter((e) => e.path !== path && !e.path.startsWith(`${path}/`));
    },
    check: async () => ({ intact: open?.entries.length ?? 0, damaged: [], missing: [] }),
    changePassword: async () => {},
    newRecoveryCode: async () => RECOVERY,
    saveCard: async () => true,
    onLocked: () => () => {},
  };
}
