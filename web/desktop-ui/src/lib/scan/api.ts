// What the Scan & remove screen asks the app to do. Files are named by their
// number in the last report, never by path.
import { Channel, invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

import { inApp } from '../backend';
import type { AskedFor } from '../bindings/scan/AskedFor';
import type { DefenderAnswer } from '../bindings/scan/DefenderAnswer';
import type { Quarantined } from '../bindings/scan/Quarantined';
import type { QuarantineItem } from '../bindings/scan/QuarantineItem';
import type { Restored } from '../bindings/scan/Restored';
import type { ScanProgress } from '../bindings/scan/ScanProgress';
import type { ScanReport } from '../bindings/scan/ScanReport';
import type { ScanSetup } from '../bindings/scan/ScanSetup';

export interface ScanApi {
  setup(): Promise<ScanSetup>;
  /** What the right-click menu or a drop asked to scan, once. `picked` then scans it. */
  asked(): Promise<AskedFor | null>;
  /** Opens Windows' own dialog. `null` if the person closed it. */
  pick(folder: boolean): Promise<string | null>;
  /** Picks the USB drive of a `watch.stick.new` event and returns its name. `picked` then scans it. */
  stick(about: string): Promise<string>;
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
  stick: (about) => invoke('scan_stick', { about }),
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

/**
 * Hears an event of the app. A plain browser has none, so tests send their own,
 * as `hu-sample-<name>`. Returns how to stop.
 */
export function onApp<T>(name: string, callback: (payload: T) => void): () => void {
  if (!inApp) {
    const listener = (event: Event) => callback((event as CustomEvent<T>).detail);
    window.addEventListener(`hu-sample-${name}`, listener);
    return () => window.removeEventListener(`hu-sample-${name}`, listener);
  }
  const stop = listen<T>(name, (event) => callback(event.payload));
  return () => void stop.then((off) => off());
}

/** Calls back when a second start of Hüter or a drop asked for a scan. */
export const onScanAsked = (callback: () => void) => onApp('scan-asked', callback);

/** Calls back with whether files are being held over the window. */
export const onDropOver = (callback: (over: boolean) => void) => onApp('drop-over', callback);
