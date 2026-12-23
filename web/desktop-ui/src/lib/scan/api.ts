// What the Scan & remove screen asks the app to do. Files are named by their
// number in the last report, never by path.
import { Channel, invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

import { inApp } from '../backend';
import type { DefenderAnswer } from '../bindings/scan/DefenderAnswer';
import type { Quarantined } from '../bindings/scan/Quarantined';
import type { QuarantineItem } from '../bindings/scan/QuarantineItem';
import type { Restored } from '../bindings/scan/Restored';
import type { ScanProgress } from '../bindings/scan/ScanProgress';
import type { ScanReport } from '../bindings/scan/ScanReport';
import type { ScanSetup } from '../bindings/scan/ScanSetup';

export interface ScanApi {
  setup(): Promise<ScanSetup>;
  /** What the right-click menu asked to scan, once. `picked` then scans it. */
  asked(): Promise<string | null>;
  /** Opens Windows' own dialog. `null` if the person closed it. */
  pick(folder: boolean): Promise<string | null>;
  /** `quick`, `picked` or a drive such as `C:`. */
  start(place: string, withClamav: boolean, onProgress: (progress: ScanProgress) => void): Promise<ScanReport>;
  quarantine(chosen: number[]): Promise<Quarantined>;
  allow(file: number): Promise<void>;
  forgetAllowed(): Promise<void>;
  askDefender(file: number): Promise<DefenderAnswer>;

  items(): Promise<QuarantineItem[]>;
  restore(id: string, keepBoth: boolean): Promise<Restored>;
  remove(id: string): Promise<QuarantineItem[]>;
}

const app: ScanApi = {
  setup: () => invoke('scan_setup'),
  asked: () => invoke('scan_asked'),
  pick: (folder) => invoke('scan_pick', { folder }),
  start: (place, withClamav, onProgress) =>
    invoke('scan_start', { place, withClamav, progress: new Channel<ScanProgress>(onProgress) }),
  quarantine: (chosen) => invoke('scan_quarantine', { chosen }),
  allow: (file) => invoke('scan_allow', { file }),
  forgetAllowed: () => invoke('scan_allowed_forget'),
  askDefender: (file) => invoke('scan_ask_defender', { file }),

  items: () => invoke('quarantine_items'),
  restore: (id, keepBoth) => invoke('quarantine_restore', { id, keepBoth }),
  remove: (id) => invoke('quarantine_delete', { id }),
};

/** In a plain browser the screen works on made-up files. */
export const scanner = async (): Promise<ScanApi> => (inApp ? app : (await import('./sample')).sampleScanner);

/** Calls back when a second start of Hüter asked for a scan. Returns how to stop. */
export function onScanAsked(callback: () => void): () => void {
  if (!inApp) return () => {};
  const stop = listen('scan-asked', callback);
  return () => void stop.then((off) => off());
}
