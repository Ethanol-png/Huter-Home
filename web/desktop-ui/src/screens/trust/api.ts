// What the Settings screen asks the app to do. The screen never sends text or a
// path: the app writes what it showed, where the person says.
import { invoke } from '@tauri-apps/api/core';

import { inApp } from '../../lib/backend';
import type { HealthReport } from '../../lib/bindings/trust/HealthReport';
import type { Exported } from '../../lib/bindings/trust/Exported';
import type { Outcome } from '../../lib/bindings/trust/Outcome';
import type { OwnData } from '../../lib/bindings/trust/OwnData';

export interface TrustApi {
  /** The whole support report. */
  report(): Promise<string>;
  /** Saves that report. `false` if the dialog was closed. */
  saveReport(): Promise<boolean>;
  /** The health report, as the screen shows it. */
  health(): Promise<HealthReport>;
  /** Saves the page of that report. `false` if the dialog was closed. */
  saveHealth(): Promise<boolean>;
  /** What Hüter keeps about the person, by id. */
  data(): Promise<OwnData[]>;
  /** Copies into a new folder. Nothing if the dialog was closed. */
  exportData(chosen: string[]): Promise<Exported | null>;
  /** Deletes. It can't be undone. */
  forgetData(chosen: string[]): Promise<Outcome[]>;
}

const app: TrustApi = {
  report: () => invoke('support_report'),
  saveReport: () => invoke('support_report_save'),
  health: () => invoke('health_report'),
  saveHealth: () => invoke('health_report_save'),
  data: () => invoke('own_data_list'),
  exportData: (chosen) => invoke('own_data_export', { chosen }),
  forgetData: (chosen) => invoke('own_data_forget', { chosen }),
};

/** In a plain browser the screen works on made-up facts. */
export const trustApi = async (): Promise<TrustApi> => (inApp ? app : (await import('./sample')).sampleTrust);
