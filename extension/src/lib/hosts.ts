import { getDomain, getPublicSuffix } from 'tldts';

const PSL = { allowPrivateDomains: true, extractHostname: false, validateHostname: false } as const;

/**
 * Services where anyone can open a site under a shared name, missing from the public suffix list
 * that covers the others (github.io, pages.dev, blogspot.com and many more).
 */
const SHARED_HOSTING = new Set([
  '000webhostapp.com', 'amebaownd.com', 'brizy.site', 'canva.site', 'freshdesk.com', 'glitch.me', 'godaddysites.com',
  'hostingerapp.com', 'hostingersite.com', 'jimdofree.com', 'jimdosite.com', 'livejournal.com', 'medium.com', 'mybluehost.me',
  'myportfolio.com', 'mystrikingly.com', 'odoo.com', 'over-blog.com', 'sharepoint.com', 'site123.me', 'stores.jp',
  'strikingly.com', 'substack.com', 'systeme.io', 'tilda.ws', 'tumblr.com', 'ucraft.net', 'ukit.me', 'webador.com',
  'weebly.com', 'wordpress.com', 'zendesk.com', 'zohosites.com',
]);

/** Parses an http(s) address. Anything else (about:, file:, extension pages) returns null. */
export function parseWebUrl(url: string): URL | null {
  try {
    const parsed = new URL(url);
    return parsed.protocol === 'http:' || parsed.protocol === 'https:' ? parsed : null;
  } catch {
    return null;
  }
}

/** Host name in the form every list uses: lower case, no trailing dot, no brackets removed. */
export function normaliseHost(host: string): string {
  return host.toLowerCase().replace(/\.$/, '');
}

export function isIpAddress(host: string): boolean {
  return /^\d{1,3}(\.\d{1,3}){3}$/.test(host) || host.startsWith('[');
}

/**
 * The part of a host name that somebody registered: "login.example.co.uk" gives "example.co.uk".
 * Sites on shared hosting count as their own site ("someone.github.io"), so allowing one of them
 * never allows its neighbours.
 */
export function siteOf(host: string): string {
  const clean = normaliseHost(host);
  if (isIpAddress(clean)) return clean;
  const domain = getDomain(clean, PSL);
  if (!domain) return clean;
  if (!isOnSharedHosting(clean, domain)) return domain;
  return clean.split('.').slice(-domain.split('.').length - 1).join('.');
}

/** The ending that `siteOf` adds one name to: "co.uk", "github.io". */
export function publicSuffixOf(host: string): string {
  const clean = normaliseHost(host);
  const domain = getDomain(clean, PSL);
  if (domain && isOnSharedHosting(clean, domain)) return domain;
  return getPublicSuffix(clean, PSL) ?? '';
}

function isOnSharedHosting(host: string, domain: string): boolean {
  return SHARED_HOSTING.has(domain) && host !== domain && host !== `www.${domain}`;
}

/** "a.b.example.com" gives itself, "b.example.com", "example.com" and "com". */
export function hostAndParents(host: string): string[] {
  const clean = normaliseHost(host);
  if (isIpAddress(clean)) return [clean];
  const labels = clean.split('.');
  return labels.map((_, i) => labels.slice(i).join('.'));
}

/** True when `host` is `site` or a subdomain of it. */
export function isWithin(host: string, site: string): boolean {
  return host === site || host.endsWith(`.${site}`);
}
