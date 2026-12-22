import type { IndexedCMPRuleset } from '@duckduckgo/autoconsent';
import { ThreatIndex } from '../lib/threat-index.ts';

/** Files that ship with the extension, read once per background start and only when needed. */
function once<T>(load: () => Promise<T>): () => Promise<T> {
  let value: Promise<T> | undefined;
  return () => {
    value ??= load().catch((error: unknown) => {
      value = undefined;
      throw error;
    });
    return value;
  };
}

const packaged = (path: string) => fetch(chrome.runtime.getURL(path));

export const threatIndex = once(async () => new ThreatIndex(await (await packaged('lists/threats.bin')).arrayBuffer()));

/** Real sites that happen to resemble a well-known name. */
export const lookalikeExceptions = once(
  async () => new Set((await (await packaged('lists/lookalike-exceptions.json')).json()) as string[]),
);

export const cookieRules = once(
  async () => (await (await packaged('lists/cookie-rules.json')).json()) as IndexedCMPRuleset,
);
