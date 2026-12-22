import { hostAndParents, normaliseHost } from './hosts.ts';

/**
 * A compact, read-only copy of the danger list, used to explain a block and to mark search
 * results. The browser itself does the blocking with the declarativeNetRequest rules compiled
 * from the same entries.
 *
 * File layout (little endian):
 *   4 bytes   "HUT1"
 *   u32       number of categories
 *   per category: u32 category id, u32 entry count
 *   padding to a multiple of 8
 *   per category: sorted u64 keys, each the first 8 bytes of SHA-256(entry)
 *
 * An entry is a host ("bad.example") or a host and path without a query ("host.example/login").
 */
export const THREAT_KINDS = ['phishing', 'malware', 'scam'] as const;
export type ThreatKind = (typeof THREAT_KINDS)[number];

const MAGIC = 0x31545548; // "HUT1"
const MAX_PATH_PARTS = 8;

export class ThreatIndex {
  readonly #sections: { kind: ThreatKind; keys: BigUint64Array }[];

  constructor(buffer: ArrayBuffer) {
    const view = new DataView(buffer);
    if (buffer.byteLength < 8 || view.getUint32(0, true) !== MAGIC) {
      throw new Error('Danger list file is damaged: wrong header');
    }
    const count = view.getUint32(4, true);
    const headerBytes = 8 + count * 8;
    let offset = Math.ceil(headerBytes / 8) * 8;
    this.#sections = [];
    for (let i = 0; i < count; i++) {
      const kind = THREAT_KINDS[view.getUint32(8 + i * 8, true)];
      const entries = view.getUint32(12 + i * 8, true);
      if (!kind || offset + entries * 8 > buffer.byteLength) {
        throw new Error('Danger list file is damaged: wrong length');
      }
      this.#sections.push({ kind, keys: new BigUint64Array(buffer, offset, entries) });
      offset += entries * 8;
    }
  }

  get size(): number {
    return this.#sections.reduce((sum, section) => sum + section.keys.length, 0);
  }

  /** The kind of threat an address is listed as, or null when it isn't listed. */
  async lookup(url: URL): Promise<ThreatKind | null> {
    const keys = await Promise.all(lookupEntries(url).map(hashEntry));
    for (const section of this.#sections) {
      if (keys.some((key) => contains(section.keys, key))) return section.kind;
    }
    return null;
  }
}

/** Every list entry that would cover this address. */
export function lookupEntries(url: URL): string[] {
  const hosts = hostAndParents(url.hostname);
  const parts = url.pathname.split('/').filter(Boolean).slice(0, MAX_PATH_PARTS);
  const paths = parts.map((_, i) => `/${parts.slice(0, i + 1).join('/')}`);
  return hosts.flatMap((host) => [host, ...paths.map((path) => host + path)]);
}

export async function hashEntry(entry: string): Promise<bigint> {
  const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(entry));
  return new DataView(digest).getBigUint64(0, true);
}

export async function buildThreatIndex(
  entries: Record<ThreatKind, Iterable<string>>,
): Promise<ArrayBuffer> {
  const sections = await Promise.all(
    THREAT_KINDS.map(async (kind) => {
      const keys = await Promise.all([...new Set(entries[kind])].map((e) => hashEntry(normaliseEntry(e))));
      return BigUint64Array.from(new Set(keys)).sort();
    }),
  );
  const headerBytes = Math.ceil((8 + sections.length * 8) / 8) * 8;
  const buffer = new ArrayBuffer(headerBytes + sections.reduce((sum, keys) => sum + keys.length * 8, 0));
  const view = new DataView(buffer);
  view.setUint32(0, MAGIC, true);
  view.setUint32(4, sections.length, true);
  let offset = headerBytes;
  sections.forEach((keys, i) => {
    view.setUint32(8 + i * 8, i, true);
    view.setUint32(12 + i * 8, keys.length, true);
    new BigUint64Array(buffer, offset, keys.length).set(keys);
    offset += keys.length * 8;
  });
  return buffer;
}

function normaliseEntry(entry: string): string {
  const slash = entry.indexOf('/');
  return slash < 0 ? normaliseHost(entry) : normaliseHost(entry.slice(0, slash)) + entry.slice(slash);
}

function contains(keys: BigUint64Array, key: bigint): boolean {
  let low = 0;
  let high = keys.length - 1;
  while (low <= high) {
    const middle = (low + high) >>> 1;
    const value = keys[middle]!;
    if (value === key) return true;
    if (value < key) low = middle + 1;
    else high = middle - 1;
  }
  return false;
}
