import { Channel, invoke } from '@tauri-apps/api/core';

import { inApp } from '../../../lib/backend';
import type { NewDrive } from '../api';

/** A folder the person picked to be locked. */
export interface Chosen {
  path: string;
  /** Where its encrypted copy goes. */
  store: string;
  name: string;
  files: number;
  bytes: number;
  /** Why it can't be locked. Empty when it can. */
  reasons: string[];
  /** The sync app that would copy the unlocked files elsewhere. */
  synced_by: string | null;
}

export interface LockCard {
  name: string;
  recovery_code: string;
  setup_key: string | null;
  created: number;
}

export interface Locked {
  files: number;
  left: [path: string, why: string][];
  /** The program that unlocks it. */
  program: string;
}

/** What setting up a locked folder asks for. */
export interface FolderApi {
  pick(): Promise<Chosen | null>;
  create(drive: NewDrive): Promise<LockCard>;
  run(progress: (bytes: number) => void): Promise<Locked>;
  done(): Promise<void>;
}

const app: FolderApi = {
  pick: () => invoke('folder_lock_pick'),
  create: (drive) => invoke('folder_lock_create', { new: drive }),
  run: (report) => {
    const progress = new Channel<number>(report);
    return invoke('folder_lock_run', { progress });
  },
  done: () => invoke('folder_lock_done'),
};

export async function folderApi(): Promise<FolderApi> {
  return inApp ? app : (await import('./sample')).sampleFolder();
}
