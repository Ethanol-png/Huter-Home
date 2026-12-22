// What the Protect, Clean and Undo screens ask the app to do. Files are named
// by their number in the last list, never by path.
import { Channel, invoke } from '@tauri-apps/api/core';

import { inApp } from '../backend';
import type { History } from '../bindings/pc/History';
import type { DuplicateChoice } from '../bindings/pc/DuplicateChoice';
import type { Duplicates } from '../bindings/pc/Duplicates';
import type { JunkChoice } from '../bindings/pc/JunkChoice';
import type { JunkFound } from '../bindings/pc/JunkFound';
import type { JunkLine } from '../bindings/pc/JunkLine';
import type { LargeFiles } from '../bindings/pc/LargeFiles';
import type { MapFolder } from '../bindings/pc/MapFolder';
import type { MovedView } from '../bindings/pc/MovedView';
import type { Place } from '../bindings/pc/Place';
import type { Progress } from '../bindings/pc/Progress';
import type { SpeedPart } from '../bindings/pc/SpeedPart';
import type { SpeedView } from '../bindings/pc/SpeedView';
import type { Startup } from '../bindings/pc/Startup';
import type { StartupSource } from '../bindings/pc/StartupSource';

export type Report = (progress: Progress) => void;

export interface PcApi {
  openSettings(check: string): Promise<void>;
  /** Ends the running search, clean or test early. */
  stop(): Promise<void>;

  junkFind(report: Report): Promise<JunkFound>;
  /** Up to 100 files of a group, biggest first, starting at `from`. */
  junkFiles(group: string, from: number): Promise<JunkLine[]>;
  junkClean(choices: JunkChoice[], report: Report): Promise<MovedView>;
  recycleBinEmpty(): Promise<void>;

  places(): Promise<Place[]>;
  largeFilesFind(place: string, report: Report): Promise<LargeFiles>;
  largeFilesRemove(chosen: number[], report: Report): Promise<MovedView>;
  duplicatesFind(place: string, report: Report): Promise<Duplicates>;
  duplicatesRemove(choices: DuplicateChoice[], report: Report): Promise<MovedView>;
  diskMap(place: string, report: Report): Promise<MapFolder[]>;

  startupItems(): Promise<Startup>;
  startupSwitch(source: StartupSource, name: string, enabled: boolean): Promise<Startup>;

  speedResults(): Promise<SpeedView>;
  speedTest(onPart: (part: SpeedPart) => void): Promise<SpeedView>;
  speedForget(): Promise<SpeedView>;

  changes(): Promise<History>;
  /** `anyway` also replaces a newer choice. */
  changeUndo(id: string, anyway?: boolean): Promise<History>;
  heldFiles(batch: string): Promise<string[]>;
  heldRestore(batch: string, keepBoth: boolean): Promise<MovedView>;
  heldDelete(batch: string): Promise<number>;
}

const language = 'en';

const channel = <T>(listener: (message: T) => void) => new Channel<T>(listener);

const app: PcApi = {
  openSettings: (check) => invoke('open_settings', { check }),
  stop: () => invoke('job_stop'),

  junkFind: (report) => invoke('junk_find', { language, progress: channel(report) }),
  junkFiles: (group, from) => invoke('junk_files', { group, from }),
  junkClean: (choices, report) => invoke('junk_clean', { choices, progress: channel(report) }),
  recycleBinEmpty: () => invoke('recycle_bin_empty'),

  places: () => invoke('places'),
  largeFilesFind: (place, report) => invoke('large_files_find', { place, progress: channel(report) }),
  largeFilesRemove: (chosen, report) => invoke('large_files_remove', { chosen, progress: channel(report) }),
  duplicatesFind: (place, report) => invoke('duplicates_find', { place, progress: channel(report) }),
  duplicatesRemove: (choices, report) => invoke('duplicates_remove', { choices, progress: channel(report) }),
  diskMap: (place, report) => invoke('disk_map', { place, progress: channel(report) }),

  startupItems: () => invoke('startup_items'),
  startupSwitch: (source, name, enabled) => invoke('startup_switch', { source, name, enabled }),

  speedResults: () => invoke('speed_results'),
  speedTest: (onPart) => invoke('speed_test', { progress: channel(onPart) }),
  speedForget: () => invoke('speed_forget'),

  changes: () => invoke('changes', { language }),
  changeUndo: (id, anyway = false) => invoke('change_undo', { id, anyway, language }),
  heldFiles: (batch) => invoke('held_files', { batch }),
  heldRestore: (batch, keepBoth) => invoke('held_restore', { batch, keepBoth }),
  heldDelete: (batch) => invoke('held_delete', { batch }),
};

/** In a plain browser the screens work on made-up files. */
export const pc = async (): Promise<PcApi> => (inApp ? app : (await import('./sample')).samplePc);
