import type { Browser } from '../bindings/pc/Browser';
import type { Caution } from '../bindings/pc/Caution';
import type { SkipReason } from '../bindings/pc/SkipReason';

const UNITS = ['bytes', 'KB', 'MB', 'GB', 'TB'] as const;

/** Sizes as Windows' own Explorer shows them: 1 GB is 1024³ bytes. */
export function size(bytes: number): string {
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < UNITS.length - 1) {
    value /= 1024;
    unit += 1;
  }
  const digits = unit > 0 && value < 10 ? 1 : 0;
  return `${value.toFixed(digits).replace(/\.0$/, '')} ${UNITS[unit]}`;
}

export const number = (value: number, digits = 0) =>
  value.toLocaleString('en', { maximumFractionDigits: digits });

export const files = (count: number) => `${number(count)} ${count === 1 ? 'file' : 'files'}`;

export const day = (at: string | number | Date) =>
  new Date(at).toLocaleDateString('en-GB', { day: 'numeric', month: 'long' });

/** With the year, for things that may be long ago. Takes `2026-05-31`. */
export const date = (at: string) =>
  new Date(`${at}T00:00`).toLocaleDateString('en-GB', { day: 'numeric', month: 'long', year: 'numeric' });

export const moment = (at: string) =>
  new Date(at).toLocaleString('en-GB', { dateStyle: 'medium', timeStyle: 'short' });

/** Splits a path into the name people look for and the folder it is in. */
export function splitPath(path: string): { name: string; folder: string } {
  const at = Math.max(path.lastIndexOf('\\'), path.lastIndexOf('/'));
  return { name: path.slice(at + 1), folder: path.slice(0, at) };
}

export const browserNames: Record<Browser, string> = {
  chrome: 'Chrome',
  edge: 'Edge',
  brave: 'Brave',
  firefox: 'Firefox',
};

export const cautions: Record<Caution, string> = {
  'signs-you-out': 'Signs you out',
  'slower-at-first': 'Slower at first',
  'helps-diagnose-crashes': 'Helps with crashes',
  'loses-browsing-record': 'Loses your history',
};

/** Why a file was left alone. */
export function why(reason: SkipReason): string {
  switch (reason.why) {
    case 'not-allowed':
      return "No cleaning rule covers it, so Hüter didn't touch it.";
    case 'protected':
      return 'Hüter never touches this kind of file.';
    case 'link':
      return 'It is a link to somewhere else.';
    case 'cloud-only':
      return 'It is stored in the cloud, not on this PC.';
    case 'in-use':
      return 'An app is using it.';
    case 'browser-running':
      return 'The browser is open. Close it and look again.';
    case 'changed':
      return 'It changed after you saw it.';
    case 'last-copy':
      return 'No other copy is left with the same content.';
    case 'gone':
      return 'It was already gone.';
    case 'needs-admin':
      return 'It needs administrator rights.';
    case 'not-enough-space':
      return "There isn't enough free space to keep it for undo.";
    case 'name-taken':
      return 'A newer file with the same name is there now.';
    case 'failed':
      return `It couldn't be moved: ${reason.message}`;
  }
}

/** Time left, never more exact than the estimate is. */
export function about(seconds: number): string {
  if (seconds < 45) return 'less than a minute';
  const minutes = Math.max(1, Math.round(seconds / 60));
  if (minutes < 90) return `about ${number(minutes)} ${minutes === 1 ? 'minute' : 'minutes'}`;
  return `about ${number(minutes / 60)} hours`;
}
