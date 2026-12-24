// What the sandbox card asks the app to do. The file is picked in Windows' own
// dialog; the screen never names one.
import { invoke } from '@tauri-apps/api/core';

import { inApp } from '../backend';
import type { SandboxState } from '../bindings/sandbox/SandboxState';

export interface SandboxApi {
  state(): Promise<SandboxState>;
  /** Opens Windows' own dialog. `null` if the person closed it. */
  pick(): Promise<string | null>;
  open(): Promise<void>;
}

const app: SandboxApi = {
  state: () => invoke('sandbox_state'),
  pick: () => invoke('sandbox_pick'),
  open: () => invoke('sandbox_open'),
};

/** In a plain browser the card works on a made-up file. */
export const sandbox = async (): Promise<SandboxApi> => (inApp ? app : (await import('./sample')).sampleSandbox);
