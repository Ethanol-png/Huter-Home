import { getVersion } from '@tauri-apps/api/app';
import { invoke, isTauri } from '@tauri-apps/api/core';

import type { Dashboard } from './bindings/Dashboard';
import type { ScoreDay } from './bindings/trust/ScoreDay';

/** False in a plain browser, where the screens show labelled sample data. */
export const inApp = isTauri();

/** The version of the app, or nothing in a plain browser. */
export const appVersion = async () => (inApp ? getVersion() : undefined);

/** Runs every check and returns the overview. Changes nothing. */
export async function loadDashboard(): Promise<Dashboard> {
  if (inApp) return invoke<Dashboard>('dashboard', { language: 'en' });
  const { sampleDashboard } = await import('./sample');
  return sampleDashboard(new URLSearchParams(location.search).get('sample') ?? 'home');
}

/** The score of each day Hüter was open, oldest first. */
export async function loadScores(): Promise<ScoreDay[]> {
  if (inApp) return invoke<ScoreDay[]>('score_history');
  const { sampleScores } = await import('./sample');
  return sampleScores(new URLSearchParams(location.search).get('sample') ?? 'home');
}
