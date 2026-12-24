// Deep Clean: scan, review, apply, report. Kept here, so that nothing is lost
// when the person looks at another screen.
import { SvelteMap } from 'svelte/reactivity';

import type { DeepChoice } from '../../lib/bindings/deep/DeepChoice';
import type { DeepFound } from '../../lib/bindings/deep/DeepFound';
import type { DeepItemView } from '../../lib/bindings/deep/DeepItemView';
import type { DeepProgress } from '../../lib/bindings/deep/DeepProgress';
import type { DeepReport } from '../../lib/bindings/deep/DeepReport';
import type { DeepUndone } from '../../lib/bindings/deep/DeepUndone';
import type { JunkLine } from '../../lib/bindings/pc/JunkLine';
import { dashboard } from '../../lib/dashboard.svelte';
import { pc, type PcApi } from '../../lib/pc/api';
import { DOWNLOADS, UPDATES, UPKEEP } from './deep-words';
import { job } from './job.svelte';

/** The person's ticks on one item. `differing` holds the files whose box is not like the item's. */
interface Ticks {
  ticked: boolean;
  /** File number to size, or `null` for a file saved earlier and not listed yet. */
  differing: SvelteMap<number, number | null>;
}

class Deep {
  /** `held` waits for the person: the restore point they ticked couldn't be made. */
  stage = $state<'start' | 'scanning' | 'review' | 'applying' | 'held' | 'report'>('start');
  /** Why there is no restore point, while the stage is `held`. */
  noRestorePoint = $state<string | null>(null);
  found = $state.raw<DeepFound | null>(null);
  progress = $state.raw<DeepProgress | null>(null);
  report = $state.raw<DeepReport | null>(null);
  /** The last Deep Clean, offered on the first screen. */
  last = $state.raw<DeepReport | null>(null);
  undone = $state.raw<DeepUndone | null>(null);
  error = $state<string | null>(null);
  /**
   * Where the error belongs: `bar` or `undo` for those buttons, or an item's key. Without one, it is
   * told at the top.
   */
  at = $state<string>();
  /** True once the ticks were saved, until they change. */
  saved = $state(false);
  paused = $state(false);
  keepGoing = $state(false);
  ticks = new SvelteMap<string, Ticks>();
  lines = new SvelteMap<string, JunkLine[]>();

  /** What the ticks add up to. */
  chosen = $derived.by(() => {
    let items = 0;
    let bytes = 0;
    let threats = 0;
    let fixes = 0;
    let updates = 0;
    let startup = 0;
    let upkeep = 0;
    let forGood = false;
    for (const item of this.found?.items ?? []) {
      const { ticked, differing } = this.ticksOf(item);
      const count = ticked ? item.count - differing.size : differing.size;
      if (count === 0) continue;
      items += 1;
      if (item.step === 'threats') threats += 1;
      if (item.step === 'fixes') fixes += 1;
      if (UPDATES.includes(item.step)) updates += 1;
      if (item.step === 'startup') startup += 1;
      if (UPKEEP.includes(item.step)) upkeep += 1;
      // Emptying the bin is the one choice that asks a second time.
      if (item.step === 'recycle-bin') forGood = true;
      // A saved file that hasn't been listed counts as an average one.
      const average = item.bytes / Math.max(1, item.count);
      const apart = [...differing.values()].reduce<number>((sum, size) => sum + (size ?? average), 0);
      // What an update downloads is not space that gets freed.
      if (!DOWNLOADS.includes(item.step)) bytes += ticked ? item.bytes - apart : apart;
    }
    return { items, bytes: Math.max(0, bytes), threats, fixes, updates, startup, upkeep, forGood };
  });

  async load() {
    try {
      this.last = await (await pc()).deepReport();
    } catch (reason) {
      this.error = String(reason);
    }
  }

  scan = async () => {
    if (job.label !== null) return;
    this.begin('scanning');
    this.found = null;
    this.ticks.clear();
    this.lines.clear();
    try {
      const api = await pc();
      await api.deepKeepGoing(this.keepGoing);
      const found = await job.run('Scanning this PC', () => api.deepFind(this.tell));
      for (const item of found.items) {
        const differing = new SvelteMap(item.differing.map((id) => [id, null as number | null]));
        this.ticks.set(item.key, { ticked: item.ticked, differing });
      }
      this.found = found;
      this.stage = 'review';
    } catch (reason) {
      this.error = String(reason);
      this.stage = 'start';
    }
  };

  apply = async () => {
    if (job.label !== null) return;
    const choices = this.choices();
    this.begin('applying');
    try {
      const api = await pc();
      const applied = await job.run('Cleaning up', () => api.deepApply(choices, this.tell));
      if (applied.outcome === 'no-restore-point') {
        // Nothing was changed, and the scan and the ticks are still good.
        this.noRestorePoint = applied.reason;
        this.stage = 'held';
        return;
      }
      this.report = applied.report;
      this.last = this.report;
      this.stage = 'report';
    } catch (reason) {
      this.error = String(reason);
      // The scan is used up once the run has started.
      this.stage = 'start';
    }
    this.found = null;
    void dashboard.refresh();
  };

  /** The person's choice after being told: everything else they ticked, without a restore point. */
  goOnWithout = async () => {
    if (job.label !== null) return;
    for (const item of this.found?.items ?? []) if (item.step === 'restore-point') this.tickItem(item, false);
    await this.apply();
  };

  /** The person's other choice: nothing happens. */
  stayUnchanged = () => {
    this.stage = 'review';
  };

  pause = async () => {
    this.paused = !this.paused;
    await this.ask((api) => api.deepPause(this.paused));
  };

  skip = () => this.ask((api) => api.deepSkip());

  stop = () => this.ask((api) => api.deepStop());

  setKeepGoing = async (keepGoing: boolean) => {
    this.keepGoing = keepGoing;
    await this.ask((api) => api.deepKeepGoing(keepGoing));
  };

  save = async () => {
    await this.ask(async (api) => {
      await api.deepSave(this.choices());
      this.saved = true;
    }, 'bar');
  };

  /** Drops the saved ticks and looks again. */
  startFresh = async () => {
    await this.ask((api) => api.deepForgetSaved());
    await this.scan();
  };

  undoAll = async () => {
    await this.ask(async (api) => {
      this.undone = await job.run('Putting everything back', () => api.deepUndoAll());
      this.last = await api.deepReport();
    }, 'undo');
    void dashboard.refresh();
  };

  showLast = () => {
    this.report = this.last;
    this.undone = null;
    this.stage = 'report';
  };

  home = () => {
    this.error = null;
    this.at = undefined;
    this.found = null;
    this.stage = 'start';
  };

  /** All, some or none of an item. */
  stateOf(item: DeepItemView): 'all' | 'some' | 'none' {
    const { ticked, differing } = this.ticksOf(item);
    if (differing.size === 0) return ticked ? 'all' : 'none';
    if (differing.size === item.count) return ticked ? 'none' : 'all';
    return 'some';
  }

  isTicked(item: DeepItemView, line: JunkLine): boolean {
    const { ticked, differing } = this.ticksOf(item);
    return ticked !== differing.has(line.id);
  }

  tickItem(item: DeepItemView, ticked: boolean) {
    this.saved = false;
    this.ticks.set(item.key, { ticked, differing: new SvelteMap() });
  }

  tickLine(item: DeepItemView, line: JunkLine) {
    this.saved = false;
    const { differing } = this.ticksOf(item);
    if (!differing.delete(line.id)) differing.set(line.id, line.bytes);
  }

  /** Loads the next files of an item. */
  async more(item: DeepItemView) {
    const shown = this.lines.get(item.key) ?? [];
    await this.ask(async (api) => {
      const next = await api.deepFiles(item.key, shown.length);
      const { differing } = this.ticksOf(item);
      for (const line of next) if (differing.has(line.id)) differing.set(line.id, line.bytes);
      this.lines.set(item.key, [...shown, ...next]);
    }, item.key);
  }

  private ticksOf(item: DeepItemView): Ticks {
    return this.ticks.get(item.key) ?? { ticked: false, differing: new SvelteMap() };
  }

  private choices(): DeepChoice[] {
    return [...this.ticks].map(([key, { ticked, differing }]) => ({ key, ticked, differing: [...differing.keys()] }));
  }

  private begin(stage: 'scanning' | 'applying') {
    this.stage = stage;
    this.progress = null;
    this.undone = null;
    this.error = null;
    this.at = undefined;
    this.saved = false;
    this.paused = false;
  }

  private tell = (progress: DeepProgress) => {
    this.progress = progress;
  };

  private async ask(work: (api: PcApi) => Promise<void>, at?: string) {
    this.error = null;
    this.at = at;
    try {
      await work(await pc());
    } catch (reason) {
      this.error = String(reason);
    }
  }
}

export const deep = new Deep();
