// What each part of the Clean screen has found. Kept here, so that nothing is
// lost when the person looks at another screen.
import { SvelteMap, SvelteSet } from 'svelte/reactivity';

import type { Duplicates } from '../../lib/bindings/pc/Duplicates';
import type { JunkFound } from '../../lib/bindings/pc/JunkFound';
import type { JunkGroupView } from '../../lib/bindings/pc/JunkGroupView';
import type { JunkLine } from '../../lib/bindings/pc/JunkLine';
import type { LargeFiles } from '../../lib/bindings/pc/LargeFiles';
import type { MapFolder } from '../../lib/bindings/pc/MapFolder';
import type { MovedView } from '../../lib/bindings/pc/MovedView';
import type { Place } from '../../lib/bindings/pc/Place';
import { dashboard } from '../../lib/dashboard.svelte';
import { pc, type PcApi, type Report } from '../../lib/pc/api';
import { job } from './job.svelte';

/** Look, choose, move away: the steps the first three parts share. */
export abstract class Search<Found> {
  found = $state.raw<Found | null>(null);
  moved = $state.raw<MovedView | null>(null);
  error = $state<string | null>(null);
  /** True while this part, and not another one, is working. */
  busy = $state(false);

  protected abstract clearTicks(): void;

  protected async look(label: string, find: (api: PcApi, report: Report) => Promise<Found>) {
    await this.work(label, async (api, report) => {
      this.found = null;
      this.moved = null;
      this.clearTicks();
      this.found = await find(api, report);
    });
  }

  protected async move(label: string, remove: (api: PcApi, report: Report) => Promise<MovedView>) {
    await this.work(label, async (api, report) => {
      this.moved = await remove(api, report);
      // The list names files that are gone now.
      this.found = null;
      this.clearTicks();
    });
    void dashboard.refresh();
  }

  private async work(label: string, work: (api: PcApi, report: Report) => Promise<void>) {
    if (job.label !== null) return;
    this.busy = true;
    this.error = null;
    try {
      const api = await pc();
      await job.run(label, (report) => work(api, report));
    } catch (reason) {
      this.error = String(reason);
    } finally {
      this.busy = false;
    }
  }
}

/** The person's ticks in one group. `differing` holds the items whose box is not like the group's. */
interface Ticks {
  ticked: boolean;
  differing: SvelteMap<number, number>;
}

class Junk extends Search<JunkFound> {
  ticks = new SvelteMap<string, Ticks>();
  lines = new SvelteMap<string, JunkLine[]>();
  /** Where the error belongs: a group's key, or `bin`. Without one, it is about looking or moving. */
  at = $state<string>();

  /** What the ticks add up to. */
  chosen = $derived.by(() => {
    let files = 0;
    let bytes = 0;
    for (const group of this.found?.groups ?? []) {
      const { ticked, differing } = this.ticksOf(group);
      const differingBytes = [...differing.values()].reduce((sum, size) => sum + size, 0);
      files += ticked ? group.items - differing.size : differing.size;
      bytes += ticked ? group.bytes - differingBytes : differingBytes;
    }
    return { files, bytes };
  });

  protected clearTicks() {
    this.ticks.clear();
    this.lines.clear();
  }

  find = async () => {
    this.at = undefined;
    await this.look('Looking for junk', (api, report) => api.junkFind(report));
    for (const group of this.found?.groups ?? []) {
      const ticked = group.pre_ticked && group.blocked === null;
      this.ticks.set(group.key, { ticked, differing: new SvelteMap() });
    }
  };

  clean = () => {
    this.at = undefined;
    return this.move('Moving the files out of the way', (api, report) =>
      api.junkClean(
        [...this.ticks].map(([group, { ticked, differing }]) => ({
          group,
          ticked,
          differing: [...differing.keys()],
        })),
        report,
      ),
    );
  };

  private ticksOf(group: JunkGroupView): Ticks {
    return this.ticks.get(group.key) ?? { ticked: false, differing: new SvelteMap() };
  }

  /** All, some or none of a group. */
  stateOf(group: JunkGroupView): 'all' | 'some' | 'none' {
    const { ticked, differing } = this.ticksOf(group);
    if (differing.size === 0) return ticked ? 'all' : 'none';
    if (differing.size === group.items) return ticked ? 'none' : 'all';
    return 'some';
  }

  isTicked(group: JunkGroupView, line: JunkLine): boolean {
    const { ticked, differing } = this.ticksOf(group);
    return ticked !== differing.has(line.id);
  }

  tickGroup(group: JunkGroupView, ticked: boolean) {
    this.ticks.set(group.key, { ticked, differing: new SvelteMap() });
  }

  tickLine(group: JunkGroupView, line: JunkLine) {
    const { differing } = this.ticksOf(group);
    if (!differing.delete(line.id)) differing.set(line.id, line.bytes);
  }

  /** Loads the next files of a group. */
  async more(group: JunkGroupView) {
    const shown = this.lines.get(group.key) ?? [];
    this.error = null;
    this.at = group.key;
    try {
      const next = await (await pc()).junkFiles(group.key, shown.length);
      this.lines.set(group.key, [...shown, ...next]);
    } catch (reason) {
      this.error = String(reason);
    }
  }

  emptyRecycleBin = async () => {
    this.error = null;
    this.at = 'bin';
    try {
      await (await pc()).recycleBinEmpty();
      if (this.found) this.found = { ...this.found, recycle_bin: { items: 0, bytes: 0 } };
    } catch (reason) {
      this.error = String(reason);
    }
  };
}

class BigFiles extends Search<LargeFiles> {
  ticks = new SvelteSet<number>();

  bytes = $derived(
    [...this.ticks].reduce((sum, index) => sum + (this.found?.files[index]?.bytes_on_disk ?? 0), 0),
  );

  protected clearTicks() {
    this.ticks.clear();
  }

  find = (place: string) =>
    this.look('Looking for big files', (api, report) => api.largeFilesFind(place, report));

  remove = () =>
    this.move('Moving the files out of the way', (api, report) =>
      api.largeFilesRemove([...this.ticks], report),
    );
}

class SameFiles extends Search<Duplicates> {
  /** Ticked copies as "set/copy". */
  ticks = new SvelteSet<string>();

  bytes = $derived(
    [...this.ticks].reduce((sum, key) => sum + (this.found?.sets[Number(key.split('/')[0])]?.bytes_each ?? 0), 0),
  );

  protected clearTicks() {
    this.ticks.clear();
  }

  /** How many copies of a set have no tick. */
  left = (set: number, copies: number) =>
    copies - Array.from({ length: copies }).filter((_, copy) => this.ticks.has(`${set}/${copy}`)).length;

  find = (place: string) =>
    this.look('Comparing files', (api, report) => api.duplicatesFind(place, report));

  remove = () => {
    const choices = new Map<number, number[]>();
    for (const key of this.ticks) {
      const [set = 0, copy = 0] = key.split('/').map(Number);
      choices.set(set, [...(choices.get(set) ?? []), copy]);
    }
    return this.move('Comparing once more, then moving the copies', (api, report) =>
      api.duplicatesRemove(
        [...choices].map(([set, copies]) => ({ set, copies })),
        report,
      ),
    );
  };
}

class DiskMap extends Search<MapFolder[]> {
  protected clearTicks() {}

  find = (place: string) => this.look('Measuring folders', (api, report) => api.diskMap(place, report));
}

class Places {
  all = $state.raw<Place[]>([]);
  picked = $state<string | null>('own');
  error = $state<string | null>(null);

  load = async () => {
    if (this.all.length > 0) return;
    try {
      this.all = await (await pc()).places();
    } catch (reason) {
      this.error = String(reason);
    }
  };
}

export const junk = new Junk();
export const bigFiles = new BigFiles();
export const sameFiles = new SameFiles();
export const diskMap = new DiskMap();
export const places = new Places();
