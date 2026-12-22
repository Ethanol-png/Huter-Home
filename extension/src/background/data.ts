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

export const cookieRules = once(
  async () => (await (await packaged('lists/cookie-rules.json')).json()) as IndexedCMPRuleset,
);
