import { SvelteSet } from 'svelte/reactivity';

import type { InstalledApp } from '../../lib/bindings/pc/InstalledApp';
import type { LeftoversFound } from '../../lib/bindings/pc/LeftoversFound';
import type { LeftoverStays } from '../../lib/bindings/pc/LeftoverStays';
import { pc } from '../../lib/pc/api';
import { job } from './job.svelte';
import { Search } from './stores.svelte';

/** How often to look whether the uninstaller is done. */
const POLL_MS = 1500;

/** Removing an app: its own uninstaller first, then what it leaves behind. */
class Apps extends Search<LeftoversFound> {
  installed = $state.raw<InstalledApp[] | null>(null);
  /** The app whose uninstaller was started. */
  removing = $state.raw<InstalledApp | null>(null);
  /** True while that uninstaller is open. */
  waiting = $state(false);
  /** Numbers of the ticked leftovers. */
  ticks = new SvelteSet<number>();
  keys = $state(0);
  keysLeft = $state.raw<LeftoverStays[]>([]);
  /** The app in the list whose button the error belongs to. */
  at = $state<string>();

  private timer: ReturnType<typeof setTimeout> | undefined;

  protected clearTicks() {
    this.ticks.clear();
  }

  private async attempt(work: () => Promise<void>, at?: string) {
    this.error = null;
    this.at = at;
    try {
      await work();
    } catch (reason) {
      this.error = String(reason);
    }
  }

  load = () =>
    this.attempt(async () => {
      this.installed = await (await pc()).appsInstalled();
    });

  uninstall = (app: InstalledApp) =>
    this.attempt(async () => {
      await (await pc()).appUninstall(app.id);
      this.removing = app;
      this.waiting = true;
      this.poll();
    }, app.id);

  private poll() {
    this.timer = setTimeout(async () => {
      if (!(await this.lookIfGone()) && this.waiting) this.poll();
    }, POLL_MS);
  }

  /** Looks for leftovers once the app is gone, and nothing else is running. */
  private async lookIfGone(): Promise<boolean> {
    let gone = false;
    await this.attempt(async () => {
      gone = !(await (await pc()).appIsInstalled());
    });
    if (!gone || !this.waiting || job.label !== null) return false;
    clearTimeout(this.timer);
    this.waiting = false;
    await this.look('Looking for what it left behind', (api, report) => api.appLeftovers(report));
    return true;
  }

  /** The person closed the uninstaller, with or without letting it finish. */
  uninstallerClosed = async () => {
    if (!(await this.lookIfGone())) this.backToList();
  };

  backToList = () => {
    clearTimeout(this.timer);
    this.waiting = false;
    this.removing = null;
    this.found = null;
    this.moved = null;
    this.clearTicks();
    void this.load();
  };

  removeLeftovers = () =>
    this.move('Clearing up', async (api, report) => {
      const { files, keys, keys_left } = await api.appLeftoversRemove([...this.ticks], report);
      this.keys = keys;
      this.keysLeft = keys_left;
      return files;
    });
}

export const apps = new Apps();
