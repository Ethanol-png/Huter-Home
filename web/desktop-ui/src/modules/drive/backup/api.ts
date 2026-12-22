import { Channel, invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

import { inApp } from '../../../lib/backend';
import type { DriveInfo, NewDrive, PluggedIn, Unlock } from '../api';

/** A place that has, or can get, a backup. */
export interface BackupPlace {
  path: string;
  /** The folder the backup is in, or will be. */
  folder: string;
  stick: PluggedIn | null;
  backup: DriveInfo | null;
}

export interface LastBackup {
  name: string;
  made: number;
  files: number;
  skipped: number;
  intact: boolean | null;
}

export interface BackupOverview {
  folders: string[];
  places: BackupPlace[];
  last: LastBackup | null;
}

export interface Version {
  /** When it was made, in seconds since 1970. Also its name. */
  made: number;
  pc: string;
  sources: string[];
  files: number;
  bytes: number;
  new_bytes: number;
  skipped: number;
  skipped_list: [path: string, why: string][];
}

export interface OpenBackup {
  info: DriveInfo;
  folder: string;
  read_only: boolean;
  repairs: ('header' | 'index' | 'files')[];
  versions: Version[];
}

export interface MadeBackup {
  backup: OpenBackup;
  recovery_code: string;
  setup_key: string | null;
}

export interface Progress {
  done: number;
  total: number;
}

export interface RunReport {
  /** Nothing if it was stopped. */
  version: Version | null;
  tried: { path: string; intact: boolean } | null;
}

export interface RestoreReport {
  folder: string;
  restored: number;
  bytes: number;
  failed: [path: string, why: string][];
  stopped: boolean;
}

export interface VersionCheck {
  intact: number;
  damaged: string[];
  stopped: boolean;
}

export interface FileRow {
  path: string;
  name: string;
  folder: boolean;
  size: number;
  files: number;
}

type Report = (progress: Progress) => void;

/** Everything the backup part of the drive screen can ask for. */
export interface BackupApi {
  overview(): Promise<BackupOverview>;
  /** Nothing if the dialog was closed. */
  addFolder(): Promise<string[] | null>;
  removeFolder(folder: string): Promise<string[]>;
  pickPlace(): Promise<BackupPlace | null>;
  create(backup: NewDrive): Promise<MadeBackup>;
  unlock(unlock: Unlock): Promise<OpenBackup>;
  current(): Promise<OpenBackup | null>;
  lock(): Promise<void>;
  run(report: Report): Promise<RunReport>;
  stop(): Promise<void>;
  files(made: number, folder: string | null): Promise<FileRow[]>;
  restore(made: number, path: string | null, report: Report): Promise<RestoreReport | null>;
  check(made: number, report: Report): Promise<VersionCheck>;
  removeVersion(made: number): Promise<void>;
  changePassword(password: string): Promise<void>;
  newRecoveryCode(): Promise<string>;
  /** Calls back when the backup locks itself. Returns how to stop listening. */
  onLocked(callback: () => void): () => void;
}

const app: BackupApi = {
  overview: () => invoke('backup_overview'),
  addFolder: () => invoke('backup_add_folder'),
  removeFolder: (folder) => invoke('backup_remove_folder', { folder }),
  pickPlace: () => invoke('backup_pick_place'),
  create: (backup) => invoke('backup_create', { new: backup }),
  unlock: (unlock) => invoke('backup_unlock', { unlock }),
  current: () => invoke('backup_current'),
  lock: () => invoke('backup_lock'),
  run: (report) => invoke('backup_run', { progress: new Channel<Progress>(report) }),
  stop: () => invoke('backup_stop'),
  files: (made, folder) => invoke('backup_files', { made, folder }),
  restore: (made, path, report) =>
    invoke('backup_restore', { made, path, progress: new Channel<Progress>(report) }),
  check: (made, report) => invoke('backup_check', { made, progress: new Channel<Progress>(report) }),
  removeVersion: (made) => invoke('backup_remove_version', { made }),
  changePassword: (password) => invoke('backup_change_password', { password }),
  newRecoveryCode: () => invoke('backup_new_recovery_code'),
  onLocked: (callback) => {
    const stop = listen('backup-locked', callback);
    return () => void stop.then((off) => off());
  },
};

let sample: BackupApi | undefined;

export async function backupApi(): Promise<BackupApi> {
  if (inApp) return app;
  // Only one, so that a pretend backup also carries on behind another screen.
  return (sample ??= (await import('./sample')).sampleBackups());
}
