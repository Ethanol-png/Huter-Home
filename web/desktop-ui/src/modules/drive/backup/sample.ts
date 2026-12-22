/** Pretend backups for looking at the screens in a plain browser. */
import { needsAuthenticator } from '../../../lib/encryption/menus';
import type { DriveInfo } from '../api';
import { CODE, DAY, MADE, PASSWORD, RECOVERY, SAMPLE_STICKS, SETUP, fail } from '../sample';
import type { BackupApi, BackupPlace, FileRow, OpenBackup, Progress, Version } from './api';

const info: DriveInfo = {
  drive_id: 'b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0',
  name: 'Family PC',
  method: 'password-authenticator',
  cipher: 'xchacha20-poly1305',
  created: MADE - 40 * DAY,
};

const version = (made: number, files: number, bytes: number, new_bytes: number): Version => ({
  made,
  pc: 'SAMPLE-PC',
  sources: ['C:\\Users\\Sample\\Documents', 'C:\\Users\\Sample\\Pictures'],
  files,
  bytes,
  new_bytes,
  skipped: 0,
  skipped_list: [],
});

const ROWS: Record<string, FileRow[]> = {
  '': [
    { path: 'Documents', name: 'Documents', folder: true, size: 310_000_000, files: 412 },
    { path: 'Pictures', name: 'Pictures', folder: true, size: 41_000_000_000, files: 9_310 },
  ],
  Documents: [
    { path: 'Documents/Letters', name: 'Letters', folder: true, size: 2_400_000, files: 61 },
    { path: 'Documents/Budget.xlsx', name: 'Budget.xlsx', folder: false, size: 84_000, files: 1 },
  ],
};

export function sampleBackups(): BackupApi {
  const query = new URLSearchParams(location.search);
  const none = query.get('sample') === 'empty';
  let folders = ['C:\\Users\\Sample\\Documents', 'C:\\Users\\Sample\\Pictures'];
  let versions = [
    version(MADE, 9_722, 41_310_000_000, 212_000_000),
    version(MADE - 9 * DAY, 9_640, 41_100_000_000, 38_900_000_000),
  ];
  let open: OpenBackup | null = null;
  let stopped = false;

  const places: BackupPlace[] = SAMPLE_STICKS.map((stick, i) => ({
    path: stick.path,
    folder: `${stick.path}Huter Backup`,
    stick,
    backup: i === 0 ? info : null,
  }));

  /** Counts up for a moment, like a real copy. Returns whether it finished. */
  async function work(report: (progress: Progress) => void): Promise<boolean> {
    const total = 212_000_000;
    stopped = false;
    for (let i = 0; i <= 10; i++) {
      report({ done: (total * i) / 10, total });
      await new Promise((resolve) => setTimeout(resolve, query.has('slow') ? 400 : 20));
      if (stopped) return false;
    }
    return true;
  }

  const opened = (now: DriveInfo, folder: string, list: Version[]): OpenBackup => ({
    info: now,
    folder,
    read_only: false,
    repairs: [],
    versions: list,
  });

  return {
    overview: async () => ({
      folders,
      places: none ? [] : places,
      last: none || !versions[0] ? null : { name: info.name, made: versions[0].made, files: versions[0].files, skipped: 0, intact: true },
    }),
    addFolder: async () => (folders = [...folders, 'C:\\Users\\Sample\\Videos']),
    removeFolder: async (folder) => (folders = folders.filter((f) => f !== folder)),
    pickPlace: async () => ({ path: 'D:\\', folder: 'D:\\Huter Backup', stick: null, backup: null }),
    create: async ({ folder, name, method, cipher }) => {
      versions = [];
      open = opened({ ...info, name, method, cipher }, `${folder}Huter Backup`, versions);
      return { backup: open, recovery_code: RECOVERY, setup_key: needsAuthenticator(method) ? SETUP : null };
    },
    unlock: async ({ folder, password, code, setup_key, recovery_code }) => {
      if (!recovery_code && password !== PASSWORD) {
        return fail('wrong-secret', "That password or key doesn't open this drive.");
      }
      if (!recovery_code && !setup_key && code !== CODE) return fail('code-wrong', "That code isn't right.");
      open = opened(info, folder, versions);
      return open;
    },
    current: async () => open && { ...open, versions: [...versions] },
    lock: async () => {
      open = null;
    },
    run: async (report) => {
      if (query.has('full')) return fail('drive-full', 'No space left on device.');
      if (!(await work(report))) return { version: null, tried: null };
      const made = version(MADE + DAY * (versions.length + 1), 9_731, 41_320_000_000, 12_400_000);
      if (query.has('skipped')) {
        made.skipped = 1;
        made.skipped_list = [['C:\\Users\\Sample\\Documents\\Mail.pst', 'another program is using it (kept as it was in the last backup)']];
      }
      versions = [made, ...versions];
      return { version: made, tried: { path: 'Documents/Budget.xlsx', intact: !query.has('worn') } };
    },
    stop: async () => {
      stopped = true;
    },
    files: async (_made, folder) => ROWS[folder ?? ''] ?? [],
    restore: async (_made, path, report) => {
      const finished = await work(report);
      return {
        folder: 'C:\\Users\\Sample\\Desktop\\Restored files',
        restored: path ? 1 : 9_722,
        bytes: 84_000,
        failed: [],
        stopped: !finished,
      };
    },
    check: async (_made, report) => {
      const finished = await work(report);
      return { intact: 9_722, damaged: [], stopped: !finished };
    },
    removeVersion: async (made) => {
      versions = versions.filter((v) => v.made !== made);
    },
    changePassword: async () => {},
    newRecoveryCode: async () => RECOVERY,
    onLocked: () => () => {},
  };
}
