/**
 * Where the lists come from. Only lists whose licence lets us share them again are used here.
 * lists/NOTICE.md has the licence of each one, and why some well-known lists are left out.
 */
export interface Source {
  id: SourceId;
  name: string;
  licence: string;
  homepage: string;
  from: { npm: string; file: string } | { url: string };
  /** Fewer entries than this means the download was cut short or the format changed. */
  atLeast: number;
}

export type SourceId = 'phishing-database' | 'scam-blocklist' | 'badware' | 'easyprivacy' | 'nocoin' | 'popular';

const ADGUARD_RULES = (id: number) => `dist/filters/chromium-mv3/declarative/ruleset_${id}/ruleset_${id}.json`;

export const SOURCES: readonly Source[] = [
  {
    id: 'phishing-database',
    name: 'Phishing.Database (active domains)',
    licence: 'MIT',
    homepage: 'https://github.com/Phishing-Database/Phishing.Database',
    from: { url: 'https://phish.co.za/latest/phishing-domains-ACTIVE.txt' },
    atLeast: 20_000,
  },
  {
    id: 'scam-blocklist',
    name: 'Scam Blocklist by DurableNapkin',
    licence: 'MIT',
    homepage: 'https://github.com/durablenapkin/scamblocklist',
    from: { npm: '@adguard/dnr-rulesets', file: ADGUARD_RULES(256) },
    atLeast: 400,
  },
  {
    id: 'badware',
    name: 'uBlock filters: Badware risks',
    licence: 'GPL-3.0',
    homepage: 'https://github.com/uBlockOrigin/uAssets',
    from: { npm: '@adguard/dnr-rulesets', file: ADGUARD_RULES(257) },
    atLeast: 1_000,
  },
  {
    id: 'easyprivacy',
    name: 'EasyPrivacy',
    licence: 'GPL-3.0-or-later or CC BY-SA 3.0',
    homepage: 'https://easylist.to/',
    from: { npm: '@eyeo/filterlists', file: 'filterlists/D72B6F06-52B2-4FED-96A2-1BF59CDD7AEC' },
    atLeast: 30_000,
  },
  {
    id: 'nocoin',
    name: 'NoCoin',
    licence: 'MIT',
    homepage: 'https://github.com/hoshsadiq/adblock-nocoin-list',
    from: { npm: '@eyeo/filterlists', file: 'filterlists/9CC3AF4D-EB89-4100-97C6-4EEE4F8A2E82' },
    atLeast: 150,
  },
  {
    // Only used while building, to catch false alarms. It is not part of the extension.
    id: 'popular',
    name: 'Tranco list of popular sites',
    licence: 'Used for testing only, not shared',
    homepage: 'https://tranco-list.eu/',
    from: { url: 'https://tranco-list.eu/top-1m.csv.zip' },
    atLeast: 100_000,
  },
];

export const SHIPPED = SOURCES.filter((source) => source.id !== 'popular');

/** Written next to downloaded lists, and shipped with the extension so anyone can check what is inside. */
export interface ListRecord {
  id: SourceId;
  version: string;
  sha256: string;
  fetched: string;
}
