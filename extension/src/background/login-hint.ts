import { parseWebUrl, siteOf } from '../lib/hosts.ts';
import { officialBrand } from '../lib/lookalike.ts';
import { readSettings } from '../lib/settings.ts';

const SEEN = 'signInSites';
const SALT = 'signInSalt';
const MAX_SEEN = 2000;

/**
 * Answers with the site name the first time a site shows a password field, so the page can point
 * the address out once. Sites are remembered as salted hashes, so this never becomes a readable
 * list of where someone has accounts, and private windows are never remembered.
 */
export async function firstPasswordField(sender: chrome.runtime.MessageSender): Promise<{ site: string } | null> {
  const url = parseWebUrl(sender.tab?.url ?? sender.url ?? '');
  if (!url || !(await readSettings()).loginHint || officialBrand(url.hostname)) return null;
  const site = siteOf(url.hostname);
  if (sender.tab?.incognito) return null;

  const stored = await chrome.storage.local.get({ [SEEN]: [], [SALT]: '' });
  const salt = (stored[SALT] as string) || crypto.randomUUID();
  const seen = stored[SEEN] as string[];
  const mark = await shortHash(salt + site);
  if (seen.includes(mark)) return null;
  await chrome.storage.local.set({ [SALT]: salt, [SEEN]: [...seen, mark].slice(-MAX_SEEN) });
  return { site };
}

async function shortHash(text: string): Promise<string> {
  const digest = new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(text)));
  return [...digest.slice(0, 8)].map((byte) => byte.toString(16).padStart(2, '0')).join('');
}
