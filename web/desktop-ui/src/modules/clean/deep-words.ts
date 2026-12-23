import type { DeepRow } from '../../lib/bindings/deep/DeepRow';
import type { DeepStep } from '../../lib/bindings/deep/DeepStep';
import { files, number, size } from '../../lib/pc/words';

export const stepNames: Record<DeepStep, string> = {
  fixes: 'Protection and settings',
  startup: 'Start-up items',
  junk: 'Junk files',
  'browser-data': 'Browser data',
  'recycle-bin': 'Recycle bin',
  updates: 'App updates',
  health: 'Health checks',
};

/** What a finished row says, in the scan and after the changes. */
export function outcome(row: DeepRow, scanning: boolean): string {
  if (row.state.state === 'failed') return row.state.reason;
  if (row.state.state === 'skipped') return 'Skipped';
  if (row.step === 'health') return scanning && row.count > 0 ? `${number(row.count)} to look at` : 'Checked';
  if (row.count === 0) return scanning ? 'Nothing found' : 'Nothing done';
  if (row.step === 'fixes') return scanning ? `${number(row.count)} to fix` : `${number(row.count)} fixed`;
  if (row.step === 'updates') {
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
