import type { DeepRow } from '../../lib/bindings/deep/DeepRow';
import type { DeepStep } from '../../lib/bindings/deep/DeepStep';
import { files, number, size } from '../../lib/pc/words';

/** The steps that are Windows' own tools. */
export const UPKEEP: readonly DeepStep[] = ['restore-point', 'windows', 'windows-files', 'drives'];

/** The steps that install newer versions. */
export const UPDATES: readonly DeepStep[] = ['updates', 'windows-updates', 'drivers'];

/** Where an item's size is what it downloads, not space that gets freed. */
export const DOWNLOADS: readonly DeepStep[] = ['windows-updates', 'drivers'];

export const stepNames: Record<DeepStep, string> = {
  'restore-point': 'Restore point',
  threats: 'Quick malware scan',
  fixes: 'Protection and settings',
  startup: 'Start-up items',
  junk: 'Junk files',
  'browser-data': 'Browser data',
  'recycle-bin': 'Recycle bin',
  leftovers: 'Leftovers of removed apps',
  windows: 'Windows clean-up',
  'windows-files': 'Windows file check',
  updates: 'App updates',
  'windows-updates': 'Windows updates',
  drivers: 'Driver updates',
  drives: 'Drive optimisation',
  health: 'Health checks',
};

/** What a finished row says, in the scan and after the changes. */
export function outcome(row: DeepRow, scanning: boolean): string {
  if (row.state.state === 'failed') return row.state.reason;
  if (row.state.state === 'skipped') return 'Skipped';
  if (row.step === 'threats') {
    const files = row.count === 1 ? 'file' : 'files';
    if (scanning) return row.count === 0 ? 'No threats found' : `${number(row.count)} ${files} flagged`;
    return row.count === 0 ? 'Nothing moved' : `${number(row.count)} ${files} moved to quarantine`;
  }
  if (row.step === 'health') return scanning && row.count > 0 ? `${number(row.count)} to look at` : 'Checked';
  if (UPKEEP.includes(row.step)) {
    if (scanning) return row.count === 0 ? 'Nothing to offer' : `${number(row.count)} offered`;
    return row.count === 0 ? 'Nothing done' : `${number(row.count)} done`;
  }
  if (row.count === 0) return scanning ? 'Nothing found' : 'Nothing done';
  if (row.step === 'fixes') return scanning ? `${number(row.count)} to fix` : `${number(row.count)} fixed`;
  if (UPDATES.includes(row.step)) {
    const updates = row.count === 1 ? 'update' : 'updates';
    return scanning ? `${number(row.count)} ${updates} waiting` : `${number(row.count)} updated`;
  }
  if (row.step === 'startup') {
    const apps = row.count === 1 ? 'item' : 'items';
    return scanning ? `${number(row.count)} slow ${apps}` : `${number(row.count)} switched off`;
  }
  const what = `${files(row.count)}, ${size(row.bytes)}`;
  if (scanning) return `${what} found`;
  return row.step === 'recycle-bin' ? `${what} deleted` : `${what} moved away`;
}
