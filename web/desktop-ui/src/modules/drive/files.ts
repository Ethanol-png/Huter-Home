import type { Entry } from './api';

export interface Row {
  path: string;
  name: string;
  folder: boolean;
  size: number;
  /** How many files a folder holds, with those in its folders. */
  files: number;
}

/** What is directly in a folder, folders first. `''` is the top. */
export function inFolder(entries: readonly Entry[], folder: string): Row[] {
  const start = folder ? `${folder}/` : '';
  const rows = new Map<string, Row>();
  for (const entry of entries) {
    if (!entry.path.startsWith(start)) continue;
    const rest = entry.path.slice(start.length);
    const name = rest.split('/', 1)[0];
    if (!name) continue;
    const path = start + name;
    const deeper = rest !== name;
    const row = rows.get(path) ?? { path, name, folder: deeper || entry.folder, size: 0, files: 0 };
    if (!entry.folder) {
      row.size += entry.size;
      row.files += 1;
    }
    rows.set(path, row);
  }
  return [...rows.values()].sort(
    (a, b) => Number(b.folder) - Number(a.folder) || a.name.localeCompare(b.name, undefined, { numeric: true }),
  );
}

/** The folders on the way to `folder`, for the line above the list. */
export function crumbs(folder: string): { name: string; path: string }[] {
  const parts = folder ? folder.split('/') : [];
  return parts.map((name, i) => ({ name, path: parts.slice(0, i + 1).join('/') }));
}
