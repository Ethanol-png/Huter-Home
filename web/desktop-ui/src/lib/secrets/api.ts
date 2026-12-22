// What the Secret files part asks the app to do.
import { Channel, invoke } from '@tauri-apps/api/core';

import { inApp } from '../backend';
import type { SecretsFound } from '../bindings/secrets/SecretsFound';

export interface SecretsApi {
  find(onProgress: (lookedAt: number) => void): Promise<SecretsFound>;
  /** Opens the folder the file is in. */
  show(id: number): Promise<void>;
}

const app: SecretsApi = {
  find: (onProgress) => invoke('secrets_find', { progress: new Channel<number>(onProgress) }),
  show: (id) => invoke('secrets_show', { id }),
};

/** In a plain browser the screen works on made-up files. */
export const secrets = async (): Promise<SecretsApi> => (inApp ? app : (await import('./sample')).sampleSecrets);
