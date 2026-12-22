import { normaliseHost, siteOf } from '../lib/hosts.ts';
import { findLookalike, officialBrand } from '../lib/lookalike.ts';
import type { Verdict } from '../lib/messages.ts';
import type { Settings } from '../lib/settings.ts';
import { lookalikeExceptions, threatIndex } from './data.ts';

/** What the lists and the lookalike check say about an address, whatever the person allowed. */
export async function judge(url: URL, settings: Pick<Settings, 'threats' | 'lookalikes'>): Promise<Verdict> {
  const host = normaliseHost(url.hostname);
  if (settings.threats) {
    const kind = await (await threatIndex()).lookup(url);
    if (kind) return { level: 'danger', kind };
  }
  const brand = officialBrand(host);
  if (brand) return hostsOtherPeoplesPages(host) ? { level: 'unknown' } : { level: 'official', brand: { name: brand.name } };
  if (settings.lookalikes) {
    const lookalike = findLookalike(host, await lookalikeExceptions());
    if (lookalike) return { level: 'warning', lookalike };
  }
  return { level: 'unknown' };
}

export function isAllowed(url: URL, settings: Pick<Settings, 'allowed'>): boolean {
  return settings.allowed.includes(siteOf(url.hostname));
}

/**
 * Big companies also host pages that anyone can make, and scammers use them. Those never get the
 * "official" mark.
 */
const OPEN_HOSTS = [
  'sites.google.com', 'docs.google.com', 'drive.google.com', 'forms.gle', 'script.google.com', 'googleusercontent.com',
  'storage.googleapis.com', 'github.io', 'githubusercontent.com', 'gitlab.io', 'workers.dev', 'pages.dev', 'sharepoint.com',
  'forms.office.com', 'windows.net', 'amazonaws.com', 'dropboxusercontent.com', 'myshopify.com', 'godaddysites.com',
  'force.com', 'salesforce-sites.com', 'azure.com', 't.me', 'cdn.discordapp.com', 'goo.gl', 'lnkd.in', 't.co', 'amzn.to',
];

function hostsOtherPeoplesPages(host: string): boolean {
  return OPEN_HOSTS.some((open) => host === open || host.endsWith(`.${open}`));
}
