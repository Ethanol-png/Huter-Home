import punycode from 'punycode/punycode.js';
import { BRANDS, NOT_COPIES, type Brand } from './brands.ts';
import { isIpAddress, isWithin, normaliseHost, publicSuffixOf, siteOf } from './hosts.ts';

export type LookalikeReason = 'swapped-letters' | 'typo' | 'added-word' | 'hidden-in-address' | 'odd-ending';

export interface Lookalike {
  brand: string;
  officialSite: string;
  reason: LookalikeReason;
}

/** Words that phishing sites put next to a brand name. */
const LURE_WORDS = new Set(
  ('login logon signin sign secure security verify verification verified account accounts support update ' +
    'billing payment payments pay confirm confirmation auth service services help helpdesk alert alerts refund ' +
    'delivery parcel redelivery tracking wallet online unlock recover recovery restore customer team id').split(' '),
);

/** Endings that are cheap to register in bulk and common in phishing feeds. */
const CHEAP_ENDINGS = new Set(
  ('xyz top icu shop online site live support help info click link cfd sbs vip buzz rest cyou monster ' +
    'bond quest lol fun space website store pw tk ml ga cf gq').split(' '),
);

/** Letters from other alphabets that look like a Latin letter in an address bar. */
const LOOKS_LIKE: Record<string, string> = {
  а: 'a', α: 'a', ɑ: 'a', в: 'b', ь: 'b', с: 'c', ϲ: 'c', ԁ: 'd', đ: 'd', ɗ: 'd', е: 'e', ҽ: 'e', є: 'e',
  ɡ: 'g', ց: 'g', н: 'h', һ: 'h', հ: 'h', і: 'i', ı: 'i', ι: 'i', ј: 'j', к: 'k', κ: 'k', ł: 'l', ӏ: 'l',
  м: 'm', п: 'n', η: 'n', ո: 'n', о: 'o', ο: 'o', օ: 'o', ø: 'o', р: 'p', ρ: 'p', ԛ: 'q', г: 'r', ѕ: 's',
  т: 't', τ: 't', υ: 'u', ս: 'u', ц: 'u', ν: 'v', ѵ: 'v', ѡ: 'w', ω: 'w', ԝ: 'w', х: 'x', χ: 'x', у: 'y',
  γ: 'y', ү: 'y', ᴢ: 'z',
};

/** Reduces a name to how it looks at a glance, so "paypa1", "pаypal" and "paypal" come out the same. */
export function skeleton(label: string): string {
  const latin = [...label.normalize('NFKD').replace(/\p{M}/gu, '')].map((c) => LOOKS_LIKE[c] ?? c).join('');
  return latin
    .replace(/rn/g, 'm')
    .replace(/vv/g, 'w')
    .replace(/0/g, 'o')
    .replace(/[1i|!]/g, 'l')
    .replace(/3/g, 'e')
    .replace(/4/g, 'a')
    .replace(/5/g, 's')
    .replace(/7/g, 't')
    .replace(/8/g, 'b');
}

interface IndexedBrand extends Brand {
  label: string;
  look: string;
}

const INDEX: IndexedBrand[] = BRANDS.flatMap((brand) =>
  brand.labels.map((label) => ({ ...brand, label, look: skeleton(label) })),
);

/** The brand that runs this site, when it is one we know. */
export function officialBrand(host: string): Brand | null {
  const clean = normaliseHost(host);
  return BRANDS.find((brand) => brand.sites.some((site) => isWithin(clean, site))) ?? null;
}

/**
 * Says whether an address is dressed up to look like a well-known site.
 * `exceptions` holds real sites that happen to resemble a brand.
 */
export function findLookalike(host: string, exceptions: ReadonlySet<string> = new Set()): Lookalike | null {
  const clean = normaliseHost(host);
  if (isIpAddress(clean) || !clean.includes('.')) return null;
  const site = siteOf(clean);
  if (exceptions.has(site) || NOT_COPIES.includes(site) || officialBrand(clean)) return null;

  const suffix = publicSuffixOf(clean);
  const name = punycode.toUnicode(site.slice(0, site.length - suffix.length - 1));
  if (!name) return null;

  const hit = (brand: Brand, reason: LookalikeReason): Lookalike => ({
    brand: brand.name,
    officialSite: brand.sites[0]!,
    reason,
  });

  // paypal.com.account-check.example: the real address sits in front of the one that counts.
  const front = clean.slice(0, clean.length - site.length);
  if (front && !isCampusProxy(suffix)) {
    for (const brand of BRANDS) {
      if (brand.sites.some((official) => `.${front}`.includes(`.${official}.`))) return hit(brand, 'hidden-in-address');
    }
  }

  const look = skeleton(name);
  for (const brand of INDEX) {
    if (brand.label.length >= 4 && look === brand.look && name !== brand.label) return hit(brand, 'swapped-letters');
  }

  const words = name.split('-').map(skeleton);
  for (const brand of INDEX) {
    if (brand.label.length < 4) continue;
    if (words.length > 1 && words.includes(brand.look) && words.some((word) => word !== brand.look && isLure(word))) {
      return hit(brand, 'added-word');
    }
    // paypal.com-verify.example
    if (brand.sites.some((official) => `.${front}${site}`.includes(`.${official}-`))) return hit(brand, 'hidden-in-address');
    if (brand.label.length >= 5 && !brand.commonWord) {
      if (look.startsWith(brand.look) && isLure(look.slice(brand.look.length))) return hit(brand, 'added-word');
      if (look.endsWith(brand.look) && isLure(look.slice(0, -brand.look.length))) return hit(brand, 'added-word');
    }
  }

  for (const brand of INDEX) {
    if (brand.commonWord) continue;
    if (name === brand.label && CHEAP_ENDINGS.has(suffix)) return hit(brand, 'odd-ending');
    if (brand.label.length >= 6 && name[0] === brand.label[0] && isOneEditApart(name, brand.label)) return hit(brand, 'typo');
  }
  return null;
}

const LURE_LOOKS = new Set([...LURE_WORDS].map(skeleton));

function isLure(word: string): boolean {
  return LURE_LOOKS.has(word);
}

/** University library proxies put the real address in front of their own on purpose. */
function isCampusProxy(suffix: string): boolean {
  return /^(edu|ac)(\.|$)/.test(suffix);
}

/** One letter added, dropped, changed or swapped with its neighbour. */
export function isOneEditApart(a: string, b: string): boolean {
  if (a === b || Math.abs(a.length - b.length) > 1) return false;
  let start = 0;
  while (start < a.length && start < b.length && a[start] === b[start]) start++;
  const restA = a.slice(start);
  const restB = b.slice(start);
  if (restA.length === restB.length) {
    if (restA.slice(1) === restB.slice(1)) return true;
    return restA[0] === restB[1] && restA[1] === restB[0] && restA.slice(2) === restB.slice(2);
  }
  return restA.length > restB.length ? restA.slice(1) === restB : restB.slice(1) === restA;
}
