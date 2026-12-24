// What the Privacy screen asks the app to do. Pictures are picked in the
// system's dialog, and named here only by the number of their list.
import { Channel, invoke } from '@tauri-apps/api/core';

import { inApp } from '../../lib/backend';

export type Switch = 'on' | 'off' | 'off-by-policy' | 'off-for-pc' | 'not-set' | 'unknown';

export interface AppUse {
  name: string;
  id: string;
  desktop: boolean;
  allowed: 'yes' | 'no' | 'asks';
  last_used: string | null;
}

export interface Permission {
  id: string;
  switch: Switch;
  apps: AppUse[];
}

export type Detail = 'location' | 'camera' | 'taken' | 'software' | 'text' | 'preview' | 'attached' | 'other';

export interface Pictures {
  number: number;
  files: { path: string; found: Detail[] }[];
  refused: [path: string, why: string][];
}

export interface Saved {
  saved: string[];
  failed: [path: string, why: string][];
  stopped: boolean;
}

export interface Step {
  id: string;
  text: string;
  why: string;
  link?: string | null;
  link_label?: string | null;
  done: boolean;
}

export interface Guide {
  id: string;
  title: string;
  intro: string;
  checked: string;
  sections: { id: string; title: string; steps: Step[] }[];
}

export interface Card {
  id: string;
  title: string;
  means: string;
}

export interface PrivacyApi {
  /** The short cards under "Learn". */
  learn(): Promise<Card[]>;
  permissions(): Promise<Permission[]>;
  /** Nothing if the dialog was closed. */
  pick(): Promise<Pictures | null>;
  /** Nothing if no folder was picked. */
  clean(number: number, elsewhere: boolean, report: (now: { done: number; total: number }) => void): Promise<Saved | null>;
  stop(): Promise<void>;
  guides(): Promise<Guide[]>;
  tick(guide: string, step: string, done: boolean): Promise<void>;
  clear(guide: string): Promise<void>;
  open(guide: string, step: string): Promise<void>;
}

const app: PrivacyApi = {
  permissions: () => invoke('app_permissions'),
  pick: () => invoke('photo_pick'),
  clean: (number, elsewhere, report) =>
    invoke('photo_clean', { number, elsewhere, progress: new Channel(report) }),
  stop: () => invoke('photo_stop'),
  guides: () => invoke('guides'),
  learn: () => invoke('learn_cards', { language: 'en' }),
  tick: (guide, step, done) => invoke('guide_tick', { guide, step, done }),
  clear: (guide) => invoke('guide_clear', { guide }),
  open: (guide, step) => invoke('guide_open', { guide, step }),
};

let sample: PrivacyApi | undefined;

export async function privacyApi(): Promise<PrivacyApi> {
  return inApp ? app : (sample ??= (await import('./sample')).samplePrivacy());
}

/** The app's words for what went wrong. */
export function why(thrown: unknown): string {
  if (typeof thrown === 'object' && thrown && 'text' in thrown) return String(thrown.text);
  return 'Something went wrong. Try it again.';
}
