import { invoke, isTauri } from '@tauri-apps/api/core';

import type { Dashboard } from './bindings/Dashboard';

/** False in a plain browser, where the screens show labelled sample data. */
export const inApp = isTauri();

/** Runs every check and returns the overview. Changes nothing. */
export async function loadDashboard(): Promise<Dashboard> {
  if (inApp) return invoke<Dashboard>('dashboard', { language: 'en' });
  const { sampleDashboard } = await import('./sample');
  return sampleDashboard(new URLSearchParams(location.search).get('sample') ?? 'home');
}
