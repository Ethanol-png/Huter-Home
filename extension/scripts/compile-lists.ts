/** Turns downloaded lists into the browser's own blocking rules. Pure functions, tested in test/unit. */
import { hostAndParents, isIpAddress, normaliseHost, siteOf } from '../src/lib/hosts.ts';
import { findLookalike } from '../src/lib/lookalike.ts';
import { buildThreatIndex, type ThreatKind } from '../src/lib/threat-index.ts';

export interface Condition {
  urlFilter?: string;
  regexFilter?: string;
  isUrlFilterCaseSensitive?: boolean;
  requestDomains?: string[];
  initiatorDomains?: string[];
  excludedInitiatorDomains?: string[];
  resourceTypes?: string[];
  excludedResourceTypes?: string[];
  domainType?: 'firstParty' | 'thirdParty';
}

export interface Rule {
  id: number;
  priority: number;
  action: { type: 'block' | 'allow' };
  condition: Condition;
}

export type RuleDraft = Omit<Rule, 'id'>;

export const PRIORITY = { block: 1, exception: 2, miner: 20, threat: 50 } as const;

/** Browsers promise room for this many rules to every extension. */
export const MAX_RULES = 30_000;

const EVERY_KIND_OF_REQUEST = [
  'main_frame', 'sub_frame', 'stylesheet', 'script', 'image', 'font', 'object', 'xmlhttprequest', 'ping', 'media',
  'websocket', 'other',
];

const RESOURCE_TYPES: Record<string, string> = {
  script: 'script',
  image: 'image',
  stylesheet: 'stylesheet',
  object: 'object',
  xmlhttprequest: 'xmlhttprequest',
  subdocument: 'sub_frame',
  ping: 'ping',
  websocket: 'websocket',
  media: 'media',
  font: 'font',
  other: 'other',
};

const HOST = /^(?=.{1,253}$)([a-z0-9_]([a-z0-9_-]{0,61}[a-z0-9_])?\.)+[a-z0-9-]{2,}$/;

export function isHost(text: string): boolean {
  return HOST.test(text) || isIpAddress(text);
}

/** One host per line, as Phishing.Database publishes them. */
export function parseHosts(text: string): string[] {
  return text
    .split('\n')
    .map((line) => normaliseHost(line.trim()))
    .filter(isHost);
}

/**
 * Reads the whole-site and exact-address entries of a rule set AdGuard published. Broad patterns
 * such as "/?track=*" are left out: they can match innocent sites, and couldn't be explained.
 */
export function parseAdguardRules(json: string): string[] {
  const rules = JSON.parse(json) as { action: { type: string }; condition: Condition }[];
  return rules.flatMap(({ action, condition }) => {
    const { urlFilter, resourceTypes, ...limits } = condition;
    if (action.type !== 'block' || !urlFilter || Object.keys(limits).length > 0) return [];
    if (!resourceTypes?.includes('main_frame')) return [];
    const match = /^\|\|([^/^*|]+)(?:\^|(\/[^*^|?]*)[\^|]?)$/.exec(urlFilter);
    const host = normaliseHost(match?.[1] ?? '');
    if (!isHost(host)) return [];
    const path = match![2]?.replace(/\/+$/, '') ?? '';
    return [host + path];
  });
}

/** Reads one line of an EasyList-style filter list. Returns null for anything that can't be expressed exactly. */
export function parseFilter(line: string): RuleDraft | null {
  let filter = line.trim();
  if (!filter || filter.startsWith('!') || filter.startsWith('[') || /#[@?$%]*#/.test(filter)) return null;
  const isException = filter.startsWith('@@');
  if (isException) filter = filter.slice(2);

  const condition: Condition = {};
  const options = /\$(~?[\w-]+(?:=[^,]*)?(?:,~?[\w-]+(?:=[^,]*)?)*)$/.exec(filter);
  if (options) {
    filter = filter.slice(0, options.index);
    if (!readOptions(options[1]!.split(','), condition)) return null;
  }
  if (filter.length > 2 && filter.startsWith('/') && filter.endsWith('/')) return null;
  filter = filter.replace(/^\*+|\*+$/g, '');
  if (filter.length < 4 || filter.startsWith('||*') || !/^[\x21-\x7e]+$/.test(filter)) return null;

  const host = normaliseHost(/^\|\|([^/^*|]+)\^$/.exec(filter)?.[1] ?? '');
  if (isHost(host)) condition.requestDomains = [host];
  else condition.urlFilter = condition.isUrlFilterCaseSensitive ? filter : filter.toLowerCase();

  return {
    priority: isException ? PRIORITY.exception : PRIORITY.block,
    action: { type: isException ? 'allow' : 'block' },
    condition,
  };
}

function readOptions(options: string[], condition: Condition): boolean {
  const types: string[] = [];
  const excludedTypes: string[] = [];
  for (const option of options) {
    const [name = '', value = ''] = option.split('=', 2);
    const isNot = name.startsWith('~');
    const key = isNot ? name.slice(1) : name;
    if (key === 'third-party') condition.domainType = isNot ? 'firstParty' : 'thirdParty';
    else if (key === 'match-case' && !isNot) condition.isUrlFilterCaseSensitive = true;
    else if (key === 'domain') {
      const domains = value.toLowerCase().split('|');
      if (!domains.every((domain) => isHost(domain.replace(/^~/, '')))) return false;
      const included = domains.filter((domain) => !domain.startsWith('~'));
      const excluded = domains.filter((domain) => domain.startsWith('~')).map((domain) => domain.slice(1));
      if (included.length > 0) condition.initiatorDomains = included;
      if (excluded.length > 0) condition.excludedInitiatorDomains = excluded;
    } else if (key in RESOURCE_TYPES) (isNot ? excludedTypes : types).push(RESOURCE_TYPES[key]!);
    else if (key !== 'document' || !isNot) return false;
  }
  if (types.length > 0) condition.resourceTypes = types.sort();
  // Listing exclusions replaces the browser's default of leaving pages themselves alone.
  else if (excludedTypes.length > 0) condition.excludedResourceTypes = [...excludedTypes, 'main_frame'].sort();
  return true;
}

/** Joins rules that differ only in their host into one rule, which is far cheaper for the browser. */
export function mergeRules(drafts: RuleDraft[]): Rule[] {
  const merged = new Map<string, RuleDraft & { hosts: Set<string> }>();
  const rest = new Map<string, RuleDraft>();
  for (const draft of drafts) {
    const { requestDomains, ...others } = draft.condition;
    const key = JSON.stringify([draft.priority, draft.action, others]);
    if (!requestDomains) {
      rest.set(key, draft);
      continue;
    }
    const group = merged.get(key) ?? { ...draft, hosts: new Set<string>() };
    for (const host of requestDomains) group.hosts.add(host);
    merged.set(key, group);
  }
  const grouped = [...merged.values()].map(({ hosts, ...draft }) => ({
    ...draft,
    condition: { ...draft.condition, requestDomains: withoutCoveredHosts(hosts) },
  }));
  return [...grouped, ...rest.values()].map((draft, i) => ({ id: i + 1, ...draft }));
}

/** "a.example.com" is already covered by "example.com". */
export function withoutCoveredHosts(hosts: ReadonlySet<string>): string[] {
  return [...hosts].filter((host) => !hostAndParents(host).slice(1).some((parent) => hosts.has(parent))).sort();
}

export function compileFilterList(text: string, blockPriority: number = PRIORITY.block): Rule[] {
  const drafts = text.split('\n').flatMap((line) => parseFilter(line) ?? []);
  return mergeRules(
    drafts.map((draft) => (draft.action.type === 'block' ? { ...draft, priority: blockPriority } : { ...draft, priority: blockPriority + 1 })),
  );
}

export type ThreatEntries = Record<ThreatKind, string[]>;

/** How much of a popularity list counts as very well known, and as popular. */
export const VERY_POPULAR = 1_000;
export const POPULAR = 20_000;

/**
 * Takes entries off the danger list that would block popular sites: a popular site as a whole, or
 * any host of a very popular one ("sites.google.com"). Exact addresses stay listed, and so do
 * people's own pages on shared hosting, which count as separate sites.
 */
export function removePopular(entries: ThreatEntries, ranked: readonly string[]): { kept: ThreatEntries; removed: string[] } {
  const veryPopular = new Set(ranked.slice(0, VERY_POPULAR));
  const popular = new Set(ranked.slice(0, POPULAR));
  const removed: string[] = [];
  const keep = (entry: string) => {
    if (entry.includes('/')) return true;
    const site = siteOf(entry);
    const isWholeSite = entry === site || entry === `www.${site}`;
    const isFine = veryPopular.has(site) || (isWholeSite && popular.has(site));
    if (isFine) removed.push(entry);
    return !isFine;
  };
  const kept = {
    phishing: entries.phishing.filter(keep),
    malware: entries.malware.filter(keep),
    scam: entries.scam.filter(keep),
  };
  return { kept, removed };
}

const HOSTS_PER_RULE = 100_000;
/** The add-on site of Firefox refuses files of 5 MB and more. */
const FILE_SIZE = 4_000_000;

/** Spreads rules over files: "threats-1", "threats-2" and so on. */
export function intoFiles(list: string, rules: Rule[]): Map<string, Rule[]> {
  const files: Rule[][] = [[]];
  let size = 0;
  for (const rule of rules) {
    const length = JSON.stringify(rule).length;
    if (size > 0 && size + length > FILE_SIZE) {
      files.push([]);
      size = 0;
    }
    files.at(-1)!.push(rule);
    size += length;
  }
  return new Map(files.map((file, i) => [`${list}-${i + 1}`, file]));
}

export async function compileThreats(entries: ThreatEntries): Promise<{ rules: Rule[]; index: ArrayBuffer }> {
  const all = new Set(Object.values(entries).flat());
  const hosts = withoutCoveredHosts(new Set([...all].filter((entry) => !entry.includes('/'))));
  const addresses = [...all].filter((entry) => entry.includes('/')).sort();
  const conditions: Rule['condition'][] = [];
  for (let i = 0; i < hosts.length; i += HOSTS_PER_RULE) conditions.push({ requestDomains: hosts.slice(i, i + HOSTS_PER_RULE) });
  for (const address of addresses) conditions.push({ urlFilter: `||${address}^`, isUrlFilterCaseSensitive: true });
  const rules = conditions.map((condition, i): Rule => ({
    id: i + 1,
    priority: PRIORITY.threat,
    action: { type: 'block' },
    condition: { ...condition, resourceTypes: EVERY_KIND_OF_REQUEST },
  }));
  return { rules, index: await buildThreatIndex(entries) };
}

/** Popular sites whose real address happens to resemble a well-known name. */
export function lookalikeExceptions(popular: readonly string[]): string[] {
  return popular.filter((site) => findLookalike(site)).sort();
}

/** Reads the "rank,site" lines of a popularity list. */
export function parsePopular(csv: string, limit: number): string[] {
  const sites = new Set<string>();
  for (const line of csv.split('\n')) {
    const host = normaliseHost(line.split(',')[1]?.trim() ?? '');
    if (isHost(host)) sites.add(siteOf(host));
    if (sites.size >= limit) break;
  }
  return [...sites];
}
