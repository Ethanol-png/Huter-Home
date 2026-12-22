import { Channel, invoke } from '@tauri-apps/api/core';

import { inApp } from '../../../lib/backend';

/** What would be shredded. The number stands for this exact list. */
export interface Offer {
  number: number;
  files: number;
  bytes: number;
  first: string[];
  skipped: number;
  first_skipped: [path: string, why: string][];
  kind: 'hard-disk' | 'flash' | 'unknown';
}

export interface Shredded {
  shredded: number;
  bytes: number;
  failed: [path: string, why: string][];
  stopped: boolean;
}

export interface ShredApi {
  /** Nothing if the dialog was closed. */
  pick(folder: boolean): Promise<Offer | null>;
  run(number: number, report: (progress: { done: number; total: number }) => void): Promise<Shredded>;
  stop(): Promise<void>;
}

const app: ShredApi = {
  pick: (folder) => invoke('shred_pick', { folder }),
  run: (number, report) => invoke('shred_run', { number, progress: new Channel(report) }),
  stop: () => invoke('shred_stop'),
};

let sample: ShredApi | undefined;

export async function shredApi(): Promise<ShredApi> {
  return inApp ? app : (sample ??= (await import('./sample')).sampleShredder());
}
