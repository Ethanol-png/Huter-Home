// What the Activity part asks the app to do.
import { invoke } from '@tauri-apps/api/core';

import { inApp } from '../backend';
import type { WatchView } from '../bindings/watch/WatchView';

export interface WatchApi {
  view(): Promise<WatchView>;
  switch(on: boolean): Promise<WatchView>;
  startWithWindows(on: boolean): Promise<WatchView>;
  /** `null` forgets everything the person asked not to be told about. */
  mute(about: string | null): Promise<WatchView>;
  forget(): Promise<WatchView>;
}

const app: WatchApi = {
  view: () => invoke('watch_view'),
  switch: (on) => invoke('watch_switch', { on }),
  startWithWindows: (on) => invoke('watch_start_with_windows', { on }),
  mute: (about) => invoke('watch_mute', { about }),
  forget: () => invoke('watch_forget'),
};

/** In a plain browser the screen works on made-up events. */
export const watcher = async (): Promise<WatchApi> => (inApp ? app : (await import('./sample')).sampleWatcher);
