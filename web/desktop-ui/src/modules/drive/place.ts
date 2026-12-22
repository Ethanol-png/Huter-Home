import type { DriveInfo, PluggedIn } from './api';

/** A USB stick or a folder that has, or can get, an encrypted drive. */
export interface Place {
  path: string;
  name: string;
  /** The largest file its format can hold, if that is a limit people meet. */
  largestFile: number | null;
  vault: DriveInfo | null;
  /** Whether it is a USB stick, and not a folder on the PC. */
  stick: boolean;
}

export function stickPlace(stick: PluggedIn): Place {
  return {
    path: stick.path,
    name: stick.vault?.name ?? (stick.label || 'My drive'),
    largestFile: stick.largest_file,
    vault: stick.vault,
    stick: true,
  };
}

export function folderPlace(picked: { path: string; vault: DriveInfo | null }): Place {
  return {
    path: picked.path,
    name: picked.vault?.name ?? 'My drive',
    largestFile: null,
    vault: picked.vault,
    stick: false,
  };
}
