import type { AutoconsentMessage } from './autoconsent.ts';
import type { Brand } from './brands.ts';
import type { Lookalike } from './lookalike.ts';
import type { Settings, Switch } from './settings.ts';
import type { ThreatKind } from './threat-index.ts';

export type WarningKind = ThreatKind | 'lookalike';

/** What Hüter Guard knows about one address. */
export type Verdict =
  | { level: 'danger'; kind: ThreatKind }
  | { level: 'warning'; lookalike: Lookalike }
  | { level: 'official'; brand: Pick<Brand, 'name'> }
  | { level: 'unknown' };

export interface PageStatus {
  host: string;
  site: string;
  verdict: Verdict;
  allowed: boolean;
  paused: boolean;
  settings: Settings;
}

/** Every request the background accepts, with the answer it gives. */
export interface Requests {
  'check-links': { ask: { urls: string[] }; answer: Verdict[] };
  'page-status': { ask: { url: string }; answer: PageStatus | null };
  'warning-shown': { ask: { url: string; danger: boolean }; answer: number };
  'set-switch': { ask: { name: Switch; on: boolean }; answer: void };
  'allow-site': { ask: { url: string }; answer: void };
  'forget-allowed': { ask: { site: string }; answer: void };
  'pause-site': { ask: { url: string; paused: boolean }; answer: void };
  'login-field': { ask: Record<never, never>; answer: { site: string } | null };
  'login-hint-off': { ask: Record<never, never>; answer: void };
  autoconsent: { ask: { message: AutoconsentMessage }; answer: void };
}

export type RequestType = keyof Requests;
export type Request = { [T in RequestType]: { type: T } & Requests[T]['ask'] }[RequestType];

export async function ask<T extends RequestType>(type: T, details: Requests[T]['ask']): Promise<Requests[T]['answer']> {
  return (await chrome.runtime.sendMessage({ type, ...details })) as Requests[T]['answer'];
}
