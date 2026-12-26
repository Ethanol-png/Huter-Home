// A newer version of Hüter. The screen never names a version or an address: the
// app installs what its own last look found.
import { Channel, invoke } from '@tauri-apps/api/core';

import { inApp } from '../backend';
import type { NewVersion } from '../bindings/NewVersion';

export interface UpdateApi {
  /** Asks GitHub. Nothing if this version is the newest. */
  check(): Promise<NewVersion | null>;
  /** Downloads and starts the installer. Hüter closes when it has. */
  install(progress: (bytes: number) => void): Promise<void>;
  stop(): Promise<void>;
}

const app: UpdateApi = {
  check: () => invoke('app_update_check'),
  install: (progress) => {
    const channel = new Channel<number>();
    channel.onmessage = progress;
    return invoke('app_update_install', { progress: channel });
  },
  stop: () => invoke('app_update_stop'),
};

/** A plain browser: a made-up newer version with `?update`, none without. */
const sample: UpdateApi = {
  check: async () =>
    new URLSearchParams(location.search).has('update') ? { version: '0.2.0', size: 45_000_000 } : null,
  install: async () => {
    throw { code: 'unsupported', text: 'This is sample data, so there is nothing to install.' };
  },
  stop: async () => {},
};

export const updateApi: UpdateApi = inApp ? app : sample;
