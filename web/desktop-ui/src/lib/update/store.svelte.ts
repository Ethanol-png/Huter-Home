// What the last look for a new version found, shared by the overview and the
// settings. Hüter looks by itself only if the person switched that on.
import type { NewVersion } from '../bindings/NewVersion';
import { updateApi } from './api';

const WHEN_IT_OPENS = 'huter.update.look';
const LAST = 'huter.update.last';
const DAY = 24 * 60 * 60 * 1000;

let newer = $state<NewVersion | null>(null);
let automatic = $state(localStorage.getItem(WHEN_IT_OPENS) === 'yes');

export const update = {
  get newer() {
    return newer;
  },
  get automatic() {
    return automatic;
  },
  set automatic(on: boolean) {
    automatic = on;
    localStorage.setItem(WHEN_IT_OPENS, on ? 'yes' : 'no');
  },
  async look() {
    newer = await updateApi.check();
    localStorage.setItem(LAST, String(Date.now()));
    return newer;
  },
  /** At most once a day. A failure is said when the person looks by hand. */
  async lookIfAsked() {
    if (!automatic || Date.now() - Number(localStorage.getItem(LAST)) < DAY) return;
    await this.look().catch(() => {});
  },
};
