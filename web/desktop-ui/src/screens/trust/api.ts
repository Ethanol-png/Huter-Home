// What the Settings screen asks the app to do. The screen never sends text or a
// path: the app writes what it showed, where the person says.
import { invoke } from '@tauri-apps/api/core';

import { inApp } from '../../lib/backend';

export interface TrustApi {
  /** The whole support report. */
  report(): Promise<string>;
  /** Saves that report. `false` if the dialog was closed. */
  saveReport(): Promise<boolean>;
}

const app: TrustApi = {
  report: () => invoke('support_report'),
  saveReport: () => invoke('support_report_save'),
};

/** In a plain browser the screen works on made-up facts. */
export const trustApi = async (): Promise<TrustApi> => (inApp ? app : (await import('./sample')).sampleTrust);
