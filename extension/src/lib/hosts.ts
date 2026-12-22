import { getDomain, getPublicSuffix } from 'tldts';

const PSL = { allowPrivateDomains: true, extractHostname: false, validateHostname: false } as const;

/**
 * Services where anyone can open a site or a storage folder under a shared name, missing from the
 * public suffix list that covers the others (github.io, pages.dev, blogspot.com and many more).
 * A star stands for any one name.
 */
const SHARED_HOSTING = Map.groupBy(
  `
  000webhostapp.com amebaownd.com b-cdn.net brizy.site canva.site freshdesk.com glitch.me godaddysites.com googleusercontent.com
  *.*.*.bc.googleusercontent.com hostingerapp.com hostingersite.com jimdofree.com jimdosite.com livejournal.com medium.com
  mybluehost.me obs.*.myhuaweicloud.com myportfolio.com cos.*.myqcloud.com mystrikingly.com odoo.com
  over-blog.com sharepoint.com site123.me stores.jp strikingly.com substack.com systeme.io tilda.ws tumblr.com ucraft.net
  ukit.me webador.com weebly.com wordpress.com zendesk.com zohosites.com`
    .trim()
    .split(/\s+/)
    .map((suffix) => suffix.split('.')),
  (suffix) => suffix.slice(-2).join('.'),
);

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
  const shared = sharedHostingOf(clean);
  if (shared) return clean.split('.').slice(-shared.split('.').length - 1).join('.');
  return getDomain(clean, PSL) ?? clean;
}

/** The ending that `siteOf` adds one name to: "co.uk", "github.io". */
export function publicSuffixOf(host: string): string {
  const clean = normaliseHost(host);
  return sharedHostingOf(clean) ?? getPublicSuffix(clean, PSL) ?? '';
}

/** The shared part of someone's address on shared hosting, or null for all other hosts. */
function sharedHostingOf(host: string): string | null {
  const labels = host.split('.');
  let longest = 0;
  for (const suffix of SHARED_HOSTING.get(labels.slice(-2).join('.')) ?? []) {
    const offset = labels.length - suffix.length;
    if (offset < 1 || suffix.length <= longest) continue;
    if (suffix.every((name, i) => name === '*' || name === labels[offset + i])) longest = suffix.length;
  }
  const isFrontPage = labels.length === longest + 1 && labels[0] === 'www';
  return longest > 0 && !isFrontPage ? labels.slice(-longest).join('.') : null;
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
