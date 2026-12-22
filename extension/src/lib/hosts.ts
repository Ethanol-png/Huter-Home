import { getDomain, getPublicSuffix } from 'tldts';

const PSL = { allowPrivateDomains: true, extractHostname: false, validateHostname: false } as const;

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
  return getDomain(clean, PSL) ?? clean;
}

export function publicSuffixOf(host: string): string {
  return getPublicSuffix(normaliseHost(host), PSL) ?? '';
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
