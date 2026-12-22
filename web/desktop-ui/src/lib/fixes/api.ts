// Changes the person clicks, and what the Defender, DNS, update and password
// panels show. The work is done in the app and in the hueterd service.
import { Channel, invoke } from '@tauri-apps/api/core';

import { inApp } from '../backend';
import type { DefenderView } from '../bindings/fixes/DefenderView';
import type { DnsView } from '../bindings/fixes/DnsView';
import type { Judged } from '../bindings/fixes/Judged';
import type { Trouble } from '../bindings/fixes/Trouble';
import type { Change } from '../bindings/pc/Change';
import type { JsonValue } from '../bindings/serde_json/JsonValue';
import type { Update } from '../bindings/updates/Update';

export interface FixApi {
  /** Resolves to nothing if there was nothing to change. */
  make(
    action: string,
    params: JsonValue,
    finding: string,
    onProgress?: (done: number | null) => void,
  ): Promise<Change | null>;
  defender(): Promise<DefenderView>;
  dns(): Promise<DnsView>;
  updates(): Promise<Update[]>;
  judge(password: string): Promise<Judged>;
  /** How often the password is in known leaks. */
  leaks(password: string): Promise<number>;
}

const language = 'en';

const app: FixApi = {
  make: (action, params, finding, onProgress) => {
    const progress = new Channel<number | null>(onProgress ?? (() => {}));
    return invoke('change_make', { action, params, finding, language, progress });
  },
  defender: () => invoke('defender_overview', { language }),
  dns: () => invoke('dns_overview', { language }),
  updates: () => invoke('updates_list', { language }),
  judge: (password) => invoke('password_judge', { password }),
  leaks: (password) => invoke('password_leaks', { password }),
};

/** In a plain browser the screens work on a made-up PC. */
export const fixes = async (): Promise<FixApi> => (inApp ? app : (await import('./sample')).sampleFixes);

/** What went wrong, whatever shape the app gave it. */
export const trouble = (reason: unknown): Trouble =>
  typeof reason === 'object' && reason !== null && 'means' in reason
    ? (reason as Trouble)
    : { id: '', title: "That didn't work", means: String(reason) };
