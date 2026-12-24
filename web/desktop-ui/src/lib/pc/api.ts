// What the Protect, Clean and Undo screens ask the app to do. Files are named
// by their number in the last list, never by path.
import { Channel, invoke } from '@tauri-apps/api/core';

import { inApp } from '../backend';
import type { About } from '../bindings/pc/About';
import type { Battery } from '../bindings/pc/Battery';
import type { Crashes } from '../bindings/pc/Crashes';
import type { DeepApplied } from '../bindings/deep/DeepApplied';
import type { DeepChoice } from '../bindings/deep/DeepChoice';
import type { DeepFound } from '../bindings/deep/DeepFound';
import type { DeepProgress } from '../bindings/deep/DeepProgress';
import type { DeepReport } from '../bindings/deep/DeepReport';
import type { DeepUndone } from '../bindings/deep/DeepUndone';
import type { Devices } from '../bindings/pc/Devices';
import type { DriveCard } from '../bindings/pc/DriveCard';
import type { History } from '../bindings/pc/History';
import type { Installed } from '../bindings/extensions/Installed';
import type { DuplicateChoice } from '../bindings/pc/DuplicateChoice';
import type { Duplicates } from '../bindings/pc/Duplicates';
import type { InstalledApp } from '../bindings/pc/InstalledApp';
import type { UnusedSearch } from '../bindings/pc/UnusedSearch';
import type { JunkChoice } from '../bindings/pc/JunkChoice';
import type { JunkFound } from '../bindings/pc/JunkFound';
import type { JunkLine } from '../bindings/pc/JunkLine';
import type { LargeFiles } from '../bindings/pc/LargeFiles';
import type { LeftoversFound } from '../bindings/pc/LeftoversFound';
import type { LeftoversMoved } from '../bindings/pc/LeftoversMoved';
import type { MapFolder } from '../bindings/pc/MapFolder';
import type { MovedView } from '../bindings/pc/MovedView';
import type { Roots } from '../bindings/certificates/Roots';
import type { Place } from '../bindings/pc/Place';
import type { Progress } from '../bindings/pc/Progress';
import type { SpeedPart } from '../bindings/pc/SpeedPart';
import type { SpeedView } from '../bindings/pc/SpeedView';
import type { Startup } from '../bindings/pc/Startup';
import type { StartupSource } from '../bindings/pc/StartupSource';

export type Report = (progress: Progress) => void;

export interface PcApi {
  openSettings(check: string): Promise<void>;
  /** Opens the page about the browser extension in the browser. */
  openGuard(): Promise<void>;
  /** The browsers' extensions. Only looks. */
  browserExtensions(): Promise<Installed>;
  /** The trusted root certificates that are not Windows' own. Only looks. */
  rootCertificates(): Promise<Roots>;
  /** Ends the running search, clean or test early. */
  stop(): Promise<void>;

  /** Deep Clean. The scan changes nothing. */
  deepFind(report: (progress: DeepProgress) => void): Promise<DeepFound>;
  /** Up to 100 files behind an item, biggest first, starting at `from`. */
  deepFiles(key: string, from: number): Promise<JunkLine[]>;
  /** Changes nothing if a ticked restore point can't be made, and says so. */
  deepApply(choices: DeepChoice[], report: (progress: DeepProgress) => void): Promise<DeepApplied>;
  deepPause(paused: boolean): Promise<void>;
  deepSkip(): Promise<void>;
  deepStop(): Promise<void>;
  /** Whether to go on while a game or a film fills the screen. */
  deepKeepGoing(keepGoing: boolean): Promise<void>;
  deepSave(choices: DeepChoice[]): Promise<void>;
  deepForgetSaved(): Promise<void>;
  deepReport(): Promise<DeepReport | null>;
  deepUndoAll(): Promise<DeepUndone>;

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

  appsInstalled(): Promise<InstalledApp[]>;
  /** Program folders nothing seems to use. Only looks. */
  appsUnused(): Promise<UnusedSearch>;
  /** Starts the app's own uninstaller. The next three are about the app this was last called for. */
  appUninstall(id: string): Promise<void>;
  appIsInstalled(): Promise<boolean>;
  appLeftovers(report: Report): Promise<LeftoversFound>;
  appLeftoversRemove(chosen: number[], report: Report): Promise<LeftoversMoved>;

  pcDrives(): Promise<DriveCard[]>;
  /** `null` if the PC has none. */
  pcBattery(): Promise<Battery | null>;
  pcCrashes(): Promise<Crashes>;
  pcAbout(): Promise<About>;
  pcSerialNumber(): Promise<string | null>;
  pcDevices(): Promise<Devices>;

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
  openGuard: () => invoke('guard_open'),
  browserExtensions: () => invoke('browser_extensions'),
  rootCertificates: () => invoke('root_certificates'),
  stop: () => invoke('job_stop'),

  deepFind: (report) => invoke('deep_find', { language, progress: channel(report) }),
  deepFiles: (key, from) => invoke('deep_files', { key, from }),
  deepApply: (choices, report) => invoke('deep_apply', { choices, progress: channel(report) }),
  deepPause: (paused) => invoke('deep_pause', { paused }),
  deepSkip: () => invoke('deep_skip'),
  deepStop: () => invoke('deep_stop'),
  deepKeepGoing: (keepGoing) => invoke('deep_keep_going', { keepGoing }),
  deepSave: (choices) => invoke('deep_save', { choices }),
  deepForgetSaved: () => invoke('deep_forget_saved'),
  deepReport: () => invoke('deep_report'),
  deepUndoAll: () => invoke('deep_undo_all'),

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

  appsInstalled: () => invoke('apps_installed'),
  appsUnused: () => invoke('apps_unused'),
  appUninstall: (id) => invoke('app_uninstall', { id }),
  appIsInstalled: () => invoke('app_is_installed'),
  appLeftovers: (report) => invoke('app_leftovers', { progress: channel(report) }),
  appLeftoversRemove: (chosen, report) => invoke('app_leftovers_remove', { chosen, progress: channel(report) }),

  pcDrives: () => invoke('pc_drives'),
  pcBattery: () => invoke('pc_battery'),
  pcCrashes: () => invoke('pc_crashes'),
  pcAbout: () => invoke('pc_about'),
  pcSerialNumber: () => invoke('pc_serial_number'),
  pcDevices: () => invoke('pc_devices'),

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
