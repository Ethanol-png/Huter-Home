import { Channel, invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

import { inApp } from '../../lib/backend';
import type { Cipher, Method } from '../../lib/encryption/menus';

export interface DriveInfo {
  drive_id: string;
  name: string;
  method: Method;
  cipher: Cipher;
  created: number;
}

export interface PluggedIn {
  path: string;
  label: string;
  file_system: string;
  total: number;
  free: number;
  largest_file: number | null;
  read_only: boolean;
  vault: DriveInfo | null;
  /** The names of what lies beside that drive, unencrypted. */
  loose: string[];
}

/** The app that travels on a stick, compared with the one Hüter ships. */
export type TravelApp = 'none' | 'same' | 'different';

export interface Entry {
  path: string;
  folder: boolean;
  size: number;
  modified: number | null;
}

export interface OpenDrive {
  info: DriveInfo;
  folder: string;
  read_only: boolean;
  trusted_pc: boolean;
  repairs: ('header' | 'index' | 'files')[];
  entries: Entry[];
}

export interface Strength {
  score: number;
  good_enough: boolean;
  seconds_to_guess: number;
  tip: string | null;
}

export interface NewDrive {
  folder: string;
  name: string;
  method: Method;
  cipher: Cipher;
  password?: string;
  public_key?: string;
}

export interface Made {
  drive: OpenDrive;
  recovery_code: string;
  setup_key: string | null;
}

export interface Unlock {
  folder: string;
  password?: string;
  key_file?: string;
  passphrase?: string;
  recovery_code?: string;
  code?: string;
  setup_key?: string;
  remember?: boolean;
}

export interface AddReport {
  added: number;
  bytes: number;
  originals_deleted: number;
  skipped: [path: string, why: string][];
}

export interface CheckReport {
  intact: number;
  damaged: string[];
  missing: string[];
}

export interface Problem {
  code: string;
  text: string;
}

/** Everything the drive screen can ask for. */
export interface DriveApi {
  list(): Promise<PluggedIn[]>;
  /** Nothing when this Hüter comes without the travelling app. */
  travelApp(folder: string): Promise<TravelApp | null>;
  putTravelApp(folder: string): Promise<void>;
  /** What lies unencrypted beside the open drive on its stick. */
  loose(): Promise<string[]>;
  moveIn(progress: (bytes: number) => void): Promise<AddReport>;
  pickFolder(): Promise<{ path: string; vault: DriveInfo | null } | null>;
  strength(password: string, name: string): Promise<Strength>;
  setupStart(name: string): Promise<{ qr_svg: string; setup_key: string }>;
  setupConfirm(code: string): Promise<void>;
  /** `folder` is where the drive goes; the key file may not be saved with it. */
  makeKey(passphrase: string, folder: string): Promise<{ file: string; public_key: string } | null>;
  create(drive: NewDrive): Promise<Made>;
  isTrusted(folder: string): Promise<boolean>;
  unlock(unlock: Unlock): Promise<OpenDrive>;
  current(): Promise<OpenDrive | null>;
  lock(): Promise<void>;
  add(folder: boolean, deleteOriginals: boolean, progress: (bytes: number) => void): Promise<AddReport | null>;
  copyOut(path: string): Promise<number | null>;
  remove(path: string): Promise<void>;
  check(): Promise<CheckReport>;
  changePassword(password: string): Promise<void>;
  newRecoveryCode(): Promise<string>;
  saveCard(card: string, folder: string): Promise<boolean>;
  /** Calls back when the drive locks itself. Returns how to stop listening. */
  onLocked(callback: () => void): () => void;
}

const app: DriveApi = {
  list: () => invoke('drive_list'),
  travelApp: (folder) => invoke('drive_travel_app', { folder }),
  putTravelApp: (folder) => invoke('drive_put_travel_app', { folder }),
  loose: () => invoke('drive_loose'),
  moveIn: (report) => {
    const progress = new Channel<number>(report);
    return invoke('drive_move_in', { progress });
  },
  pickFolder: () => invoke('drive_pick_folder'),
  strength: (password, name) => invoke('drive_password_strength', { password, name }),
  setupStart: (name) => invoke('drive_setup_start', { name }),
  setupConfirm: (code) => invoke('drive_setup_confirm', { code }),
  makeKey: (passphrase, folder) => invoke('drive_make_key', { passphrase, folder }),
  create: (drive) => invoke('drive_create', { new: drive }),
  isTrusted: (folder) => invoke('drive_is_trusted', { folder }),
  unlock: (unlock) => invoke('drive_unlock', { unlock }),
  current: () => invoke('drive_current'),
  lock: () => invoke('drive_lock'),
  add: (folder, deleteOriginals, report) => {
    const progress = new Channel<number>(report);
    return invoke('drive_add', { folder, deleteOriginals, progress });
  },
  copyOut: (path) => invoke('drive_copy_out', { path }),
  remove: (path) => invoke('drive_remove', { path }),
  check: () => invoke('drive_check'),
  changePassword: (password) => invoke('drive_change_password', { password }),
  newRecoveryCode: () => invoke('drive_new_recovery_code'),
  saveCard: (card, folder) => invoke('drive_save_card', { card, folder }),
  onLocked: (callback) => {
    const stop = listen('drive-locked', callback);
    return () => void stop.then((off) => off());
  },
};

export async function driveApi(): Promise<DriveApi> {
  return inApp ? app : (await import('./sample')).sampleDrive();
}

/** The sentence to show for whatever a command threw. */
export function problem(thrown: unknown): Problem {
  if (typeof thrown === 'object' && thrown && 'text' in thrown && 'code' in thrown) {
    return thrown as Problem;
  }
  return { code: 'unknown', text: 'Something went wrong. Try it again.' };
}

export function size(bytes: number): string {
  const units = ['bytes', 'KB', 'MB', 'GB', 'TB'];
  let value = bytes;
  let unit = 0;
  while (value >= 1000 && unit < units.length - 1) {
    value /= 1000;
    unit += 1;
  }
  return `${unit === 0 || value >= 100 ? Math.round(value) : value.toFixed(1)} ${units[unit]}`;
}

/** Such as `Photos, notes.txt and 3 more`. */
export function named(names: string[]): string {
  const shown = names.slice(0, 3).join(', ');
  return names.length > 3 ? `${shown} and ${names.length - 3} more` : shown;
}

/** What "other PCs" means: the travelling app is built for this system only. */
export function thisSystem(): 'Windows' | 'Linux' {
  return navigator.userAgent.includes('Windows') ? 'Windows' : 'Linux';
}

export function guessTime(seconds: number): string {
  const year = 31_557_600;
  if (seconds < 3600) return 'less than an hour';
  if (seconds < 86_400 * 2) return `about ${Math.round(seconds / 3600)} hours`;
  if (seconds < year) return `about ${Math.round(seconds / 86_400)} days`;
  if (seconds < year * 1000) return `about ${Math.round(seconds / year)} years`;
  return 'thousands of years';
}
