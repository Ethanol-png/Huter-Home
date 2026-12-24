// What the Scan & remove screen shows. Kept here, so that nothing is lost when
// the person looks at another screen.
import { SvelteMap, SvelteSet } from 'svelte/reactivity';

import type { DefenderAnswer } from '../../lib/bindings/scan/DefenderAnswer';
import type { Found } from '../../lib/bindings/scan/Found';
import type { QuarantineItem } from '../../lib/bindings/scan/QuarantineItem';
import type { ScanProgress } from '../../lib/bindings/scan/ScanProgress';
import type { ScanReport } from '../../lib/bindings/scan/ScanReport';
import type { ScanSetup } from '../../lib/bindings/scan/ScanSetup';
import { dashboard } from '../../lib/dashboard.svelte';
import { files, number, splitPath } from '../../lib/pc/words';
import { scanner, type ScanApi } from '../../lib/scan/api';
import { kindOf } from '../../lib/scan/words';
import { job } from '../clean/job.svelte';

export type Place = 'quick' | 'folder' | 'file' | (string & {});

class Scan {
  setup = $state.raw<ScanSetup | null>(null);
  place = $state<Place | null>('quick');
  withClamav = $state(false);

  progress = $state.raw<ScanProgress | null>(null);
  report = $state.raw<ScanReport | null>(null);
  /** Files of the report that still need a decision. */
  open = $state.raw<Found[]>([]);
  ticks = new SvelteSet<number>();
  /** Why a file couldn't be moved. */
  failed = new SvelteMap<number, string>();
  defender = new SvelteMap<number, DefenderAnswer | 'asking'>();

  message = $state<string | null>(null);
  error = $state<string | null>(null);
  /** What was left out of what the person asked to scan. */
  notice = $state<string | null>(null);
  /** True while a scan, and not another job, is running. */
  scanning = $state(false);
  busy = $state(false);

  bytes = $derived(this.open.reduce((sum, f) => sum + (this.ticks.has(f.id) ? f.bytes : 0), 0));

  private async act(work: (api: ScanApi) => Promise<void>) {
    this.error = null;
    this.message = null;
    this.busy = true;
    try {
      await work(await scanner());
    } catch (reason) {
      this.error = String(reason);
    } finally {
      this.busy = false;
    }
  }

  load = () =>
    this.act(async (api) => {
      this.setup = await api.setup();
    });

  /** Starts the scan that the right-click menu or a drop asked for, if one did. */
  startAsked = async () => {
    const asked = await (await scanner()).asked();
    if (asked === null) return false;
    const { count, skipped } = asked;
    const left = skipped === 1 ? '1 item was' : `${number(skipped)} items were`;
    if (count === 0) {
      this.notice = `Nothing was scanned. ${left} left out, because Hüter couldn't find ${skipped === 1 ? 'it' : 'them'}.`;
    } else {
      const note = skipped === 0 ? null : `${left} left out of this scan. Hüter takes up to 100 files and folders at once.`;
      void this.start('picked', note);
    }
    return true;
  };

  /** Scans the USB drive of an event, after a click. Throws if it is gone. */
  startStick = async (about: string) => {
    await (await scanner()).stick(about);
    void this.start('picked');
  };

  start = (asked?: 'picked', note: string | null = null) =>
    this.act(async (api) => {
      let place = asked ?? this.place ?? 'quick';
      if (place === 'folder' || place === 'file') {
        if ((await api.pick(place === 'folder')) === null) return;
        place = 'picked';
      }
      if (job.label !== null) {
        if (asked) this.message = 'Hüter is busy. Ask for this scan again when it has finished.';
        return;
      }
      this.scanning = true;
      this.progress = null;
      this.again();
      this.notice = note;
      try {
        const report = await job.run('Scanning', () =>
          api.start(place, this.withClamav, (progress) => {
            this.progress = progress;
          }),
        );
        this.report = report;
        this.open = report.found;
        for (const file of report.found) {
          // Doubtful finds and things that some people want are their choice.
          if (!file.probably_mistaken && kindOf(file) !== 'unwanted') this.ticks.add(file.id);
        }
      } finally {
        this.scanning = false;
      }
      void dashboard.refresh();
    });

  /** Back to the start. */
  again = () => {
    this.report = null;
    this.open = [];
    this.ticks.clear();
    this.failed.clear();
    this.defender.clear();
    this.message = null;
    this.notice = null;
  };

  quarantine = () =>
    this.act(async (api) => {
      const { moved, failed } = await job.run('Moving to quarantine', () => api.quarantine([...this.ticks]));
      this.failed.clear();
      for (const { file, reason } of failed) this.failed.set(file, reason);
      this.settle(moved);
      this.message = moved.length > 0 ? `${files(moved.length)} moved to quarantine.` : 'Nothing was moved.';
      if (failed.length > 0) this.message += ` ${files(failed.length)} couldn't be moved.`;
      void dashboard.refresh();
    });

  allow = (file: Found) =>
    this.act(async (api) => {
      await api.allow(file.id);
      this.settle([file.id]);
      this.message = `Hüter won't report ${splitPath(file.path).name} again, unless it changes.`;
      void dashboard.refresh();
    });

  forgetAllowed = () =>
    this.act(async (api) => {
      await api.forgetAllowed();
      this.setup = await api.setup();
      this.message = 'The next scan reports those files again.';
    });

  askDefender = async (file: Found) => {
    this.defender.set(file.id, 'asking');
    try {
      this.defender.set(file.id, await (await scanner()).askDefender(file.id));
    } catch {
      this.defender.set(file.id, 'no-answer');
    }
  };

  private settle(done: number[]) {
    this.open = this.open.filter((file) => !done.includes(file.id));
    for (const id of done) this.ticks.delete(id);
  }
}

class QuarantineList {
  items = $state.raw<QuarantineItem[] | null>(null);
  message = $state<string | null>(null);
  error = $state<string | null>(null);
  busy = $state(false);
  /** Items whose old place is taken by a newer file. */
  taken = new SvelteSet<string>();
  /** The item whose button was last clicked, and where it stood, so the answer is shown there. */
  at = $state.raw<{ id: string; index: number }>();

  private async act(work: (api: ScanApi) => Promise<void>, item?: QuarantineItem) {
    this.at = item && { id: item.id, index: this.items?.findIndex((other) => other.id === item.id) ?? 0 };
    this.error = null;
    this.message = null;
    this.busy = true;
    try {
      await work(await scanner());
    } catch (reason) {
      this.error = String(reason);
    } finally {
      this.busy = false;
    }
  }

  load = () =>
    this.act(async (api) => {
      this.items = await api.items();
    });

  restore = (item: QuarantineItem, keepBoth = false) =>
    this.act(async (api) => {
      const { path } = await api.restore(item.id, keepBoth);
      if (path === null) {
        this.taken.add(item.id);
        this.message = 'A newer file is in its old place, so nothing was changed.';
        return;
      }
      this.items = await api.items();
      this.message = `${splitPath(path).name} is back in ${splitPath(path).folder}.`;
    }, item);

  remove = (item: QuarantineItem) =>
    this.act(async (api) => {
      this.items = await api.remove(item.id);
      this.message = `${splitPath(item.path).name} is deleted for good.`;
    }, item);
}

export const scan = new Scan();
export const quarantine = new QuarantineList();
