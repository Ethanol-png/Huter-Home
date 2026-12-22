import type { RestoreReport, RunReport, VersionCheck } from './api';
import { size } from '../api';

export interface Said {
  status: 'good' | 'attention' | 'info';
  text: string;
  more?: string[];
}

export const files = (n: number) => (n === 1 ? '1 file' : `${n.toLocaleString('en')} files`);

/** Such as `22 Dec 2026, 07:15`, in the PC's own time. */
export function when(seconds: number): string {
  return new Date(seconds * 1000).toLocaleString('en-GB', { dateStyle: 'medium', timeStyle: 'short' });
}

/** Such as `C:\Users\Ada\Documents` → `Documents`. */
export function lastPart(path: string): string {
  return path.split(/[\\/]/).findLast((part) => part !== '') ?? path;
}

/** The first few lines of a long list, and how many more there are. */
function short(lines: string[], total = lines.length): string[] {
  const shown = lines.slice(0, 20);
  return total > shown.length ? [...shown, `And ${(total - shown.length).toLocaleString('en')} more`] : shown;
}

export function afterRun({ version, tried }: RunReport): Said {
  if (!version) {
    return { status: 'info', text: 'Stopped. What was stored so far is kept, and the next backup continues from there.' };
  }
  const done = `Backed up ${files(version.files)}. ${size(version.new_bytes)} was new.`;
  if (tried && !tried.intact) {
    return {
      status: 'attention',
      text: `${done} But ${tried.path} came back damaged when Hüter read it again. Back up once more, then check the new version. If that finds damage too, use another drive.`,
    };
  }
  const checked = tried ? ' Hüter read one file back, and it matched.' : '';
  if (version.skipped === 0) return { status: 'good', text: done + checked };
  return {
    status: 'attention',
    text: `${done}${checked} ${version.skipped === 1 ? "1 item couldn't" : `${version.skipped.toLocaleString('en')} items couldn't`} be read:`,
    more: short(
      version.skipped_list.map(([path, why]) => `${path}: ${why}`),
      version.skipped,
    ),
  };
}

export function afterRestore({ folder, restored, failed, stopped }: RestoreReport): Said {
  const done = `${files(restored)} restored to ${folder}, each compared with what was backed up.`;
  if (stopped) return { status: 'info', text: `Stopped. ${done}` };
  if (!failed.length) return { status: 'good', text: done };
  return {
    status: 'attention',
    text: `${done} ${files(failed.length)} couldn't be restored:`,
    more: short(failed.map(([path, why]) => `${path}: ${why}`)),
  };
}

export function afterCheck({ intact, damaged, stopped }: VersionCheck): Said {
  if (damaged.length) {
    return {
      status: 'attention',
      text: `${files(damaged.length)} can't be restored from this version. ${files(intact)} intact. The next backup stores them again if they're still on this PC.`,
      more: short(damaged),
    };
  }
  return stopped
    ? { status: 'info', text: `Stopped. ${files(intact)} read so far, and all of them are intact.` }
    : { status: 'good', text: `${files(intact)} read. Nothing is damaged.` };
}
