/**
 * Builds the extension for Edge and Chrome (dist/chromium) and for Firefox (dist/firefox).
 *
 *   node scripts/build.ts --lists sample   development build, works offline
 *   node scripts/build.ts --lists cache    real lists from `pnpm lists`; stops on any false alarm
 */
import { cp, mkdir, readFile, rm, writeFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { build } from 'esbuild';
import { siteOf } from '../src/lib/hosts.ts';
import { findLookalike } from '../src/lib/lookalike.ts';
import {
  compileFilterList, compileThreats, intoFiles, isHost, lookalikeExceptions, MAX_RULES, parseAdguardRules, parseHosts, parsePopular,
  POPULAR, PRIORITY, removePopular, VERY_POPULAR, type Rule, type ThreatEntries,
} from './compile-lists.ts';
import { joinFilters } from './firefox-rules.ts';
import { manifest, type Browser } from './manifest.ts';
import { SHIPPED, SOURCES, type ListRecord, type SourceId } from './sources.ts';
import { unzipFirst } from './zip.ts';

const ROOT = new URL('../', import.meta.url);
const DIST = new URL('dist/', ROOT);
const { version } = JSON.parse(await readFile(new URL('package.json', ROOT), 'utf8')) as { version: string };

/** Firefox goes through every rule for every request. This many take about 10 ms for a whole page. */
const MAX_FIREFOX_RULES = 1_500;

const LICENCES = [
  ['autoconsent', 'node_modules/@duckduckgo/autoconsent/LICENSE'],
  ['tldts', 'node_modules/tldts/LICENSE'],
  ['punycode', 'node_modules/punycode/LICENSE-MIT.txt'],
  ['postal-mime', 'node_modules/postal-mime/LICENSE.txt'],
  ['inter', 'node_modules/@huter/design-system/fonts/OFL-Inter.txt'],
  ['saira', 'node_modules/@huter/design-system/fonts/OFL-Saira.txt'],
] as const;

const { values } = parseArgs({ options: { lists: { type: 'string', default: 'sample' } } });
if (values.lists !== 'sample' && values.lists !== 'cache') throw new Error('--lists must be "sample" or "cache"');
const isSample = values.lists === 'sample';

const lists = await compileLists(new URL(`lists/${values.lists}/`, ROOT));
await rm(DIST, { recursive: true, force: true });
for (const browser of ['chromium', 'firefox'] as const) await buildFor(browser);
console.log(`Built ${isSample ? 'with sample lists (development only)' : 'with real lists'}: ${lists.summary}`);

async function compileLists(folder: URL) {
  const read = async (id: SourceId) => {
    const content = await readFile(new URL(id, folder));
    return content.subarray(0, 2).toString() === 'PK' ? unzipFirst(content) : content.toString('utf8');
  };
  const texts = Object.fromEntries(await Promise.all(SOURCES.map(async ({ id }) => [id, await read(id)]))) as Record<SourceId, string>;

  const entries: ThreatEntries = {
    phishing: parseHosts(texts['phishing-database']),
    malware: parseAdguardRules(texts.badware),
    scam: parseAdguardRules(texts['scam-blocklist']),
  };
  const ranked = parsePopular(texts.popular, 100_000);
  const { kept, removed } = removePopular(entries, ranked);
  const threats = await compileThreats(kept);
  const trackers = compileFilterList(texts.easyprivacy);
  const miners = compileFilterList(texts.nocoin, PRIORITY.miner);

  const counts: Record<SourceId, number> = {
    'phishing-database': entries.phishing.length,
    badware: entries.malware.length,
    'scam-blocklist': entries.scam.length,
    easyprivacy: countEntries(trackers),
    nocoin: countEntries(miners),
    popular: ranked.length,
  };
  const exceptions = lookalikeExceptions(ranked.slice(0, POPULAR));
  if (!isSample) checkLists(counts, ranked, exceptions, [threats.rules, trackers, miners], removed);

  const records = isSample
    ? []
    : (JSON.parse(await readFile(new URL('records.json', folder), 'utf8')) as ListRecord[]);
  const about = {
    sample: isSample,
    built: records[0]?.fetched ?? null,
    lists: SHIPPED.map(({ id, name, licence, homepage }) => {
      const record = records.find((other) => other.id === id);
      return { name, licence, homepage, entries: counts[id], version: record?.version ?? 'sample', sha256: record?.sha256 ?? null };
    }),
  };
  const total = threats.rules.length + trackers.length + miners.length;
  return {
    rules: { threats: threats.rules, trackers, miners },
    index: threats.index,
    exceptions,
    about,
    summary: `${Object.values(kept).flat().length} dangerous addresses, ${counts.easyprivacy} trackers, ${total} browser rules`,
  };
}

/** One rule can hold thousands of hosts, so count those. */
function countEntries(rules: Rule[]): number {
  return rules.reduce((sum, { condition }) => sum + (condition.requestDomains?.length ?? 1), 0);
}

function checkLists(counts: Record<SourceId, number>, ranked: string[], exceptions: string[], rules: Rule[][], removed: string[]): void {
  const problems = SOURCES.filter(({ id, atLeast }) => counts[id] < atLeast).map(
    ({ name, id, atLeast }) => `${name} has ${counts[id]} entries, expected at least ${atLeast}`,
  );
  const total = rules.flat().length;
  if (total > MAX_RULES) problems.push(`${total} rules, but browsers only promise room for ${MAX_RULES}`);
  const bad = rules.flat().flatMap(({ condition }) => condition.requestDomains ?? []).filter((host) => !isHost(host));
  if (bad.length > 0) problems.push(`Not host names: ${bad.slice(0, 5).join(', ')}`);
  const known = new Set(exceptions);
  const alarms = ranked.slice(0, VERY_POPULAR).filter((site) => findLookalike(site, known));
  if (alarms.length > 0) problems.push(`Lookalike warnings on popular sites: ${alarms.join(', ')}`);
  if (problems.length > 0) throw new Error(`The lists aren't safe to ship:\n- ${problems.join('\n- ')}`);
  const bySite = new Map<string, number>();
  for (const entry of removed) bySite.set(siteOf(entry), (bySite.get(siteOf(entry)) ?? 0) + 1);
  const most = [...bySite].sort(([, a], [, b]) => b - a).map(([site, count]) => (count > 1 ? `${site} (${count})` : site));
  console.log(`Left out ${removed.length} entries that would block popular sites: ${most.join(', ')}`);
  // Copies can become popular too, so these lists are worth a look now and then. src/lib/brands.ts is where they belong.
  const place = (site: string) => `${site} (${ranked.indexOf(site) + 1})`;
  console.log(`Popular sites that resemble a known name and are excepted: ${exceptions.map(place).join(', ')}`);
  const warned = ranked.slice(POPULAR).filter((site) => findLookalike(site, known));
  console.log(`Less popular ones that get a warning: ${warned.map(place).join(', ')}`);
}

async function buildFor(browser: Browser): Promise<void> {
  const out = new URL(`${browser}/`, DIST);
  const files = Object.entries(lists.rules).flatMap(([list, rules]) => [
    ...intoFiles(list, browser === 'firefox' ? joinFilters(rules) : rules),
  ]);
  const total = files.flatMap(([, rules]) => rules).length;
  if (browser === 'firefox' && total > MAX_FIREFOX_RULES) throw new Error(`${total} rules would slow Firefox down`);
  const common = {
    absWorkingDir: fileURLToPath(ROOT),
    bundle: true,
    minifySyntax: true,
    legalComments: 'inline',
    charset: 'utf8',
    target: browser === 'firefox' ? 'firefox142' : 'chrome120',
    define: { __FIREFOX__: String(browser === 'firefox') },
    logLevel: 'warning',
  } as const;

  await Promise.all([
    build({ ...common, format: 'esm', entryPoints: { background: 'src/background/index.ts' }, outdir: fileURLToPath(out) }),
    build({
      ...common,
      format: 'iife',
      entryPoints: ['cookies', 'search', 'login-hint'].map((name) => `src/content/${name}.ts`),
      outdir: fileURLToPath(new URL('content/', out)),
    }),
    build({
      ...common,
      format: 'esm',
      entryPoints: ['popup', 'blocked', 'options', 'check'].flatMap((name) => [`src/pages/${name}.ts`, `src/pages/${name}.css`]),
      outdir: fileURLToPath(out),
      loader: { '.woff2': 'file', '.svg': 'dataurl' },
      assetNames: 'fonts/[name]',
    }),
  ]);

  await Promise.all([
    ...['popup', 'blocked', 'options', 'check'].map((name) => cp(new URL(`src/pages/${name}.html`, ROOT), new URL(`${name}.html`, out))),
    cp(new URL('_locales/', ROOT), new URL('_locales/', out), { recursive: true }),
    cp(new URL('icons/', ROOT), new URL('icons/', out), { recursive: true }),
    cp(new URL('../LICENSE', ROOT), new URL('LICENSE', out)),
    cp(new URL('lists/NOTICE.md', ROOT), new URL('NOTICE.md', out)),
  ]);
  await mkdir(new URL('licences/', out), { recursive: true });
  await Promise.all(LICENCES.map(([name, file]) => cp(new URL(file, ROOT), new URL(`licences/${name}.txt`, out))));
  await mkdir(new URL('lists/', out), { recursive: true });
  await mkdir(new URL('rules/', out), { recursive: true });
  const write = (path: string, content: unknown) =>
    writeFile(new URL(path, out), content instanceof ArrayBuffer ? new Uint8Array(content) : JSON.stringify(content));
  await Promise.all([
    writeFile(new URL('manifest.json', out), `${JSON.stringify(manifest(browser, version, files.map(([name]) => name)), null, 2)}\n`),
    write('lists/threats.bin', lists.index),
    write('lists/lookalike-exceptions.json', lists.exceptions),
    write('lists/about.json', lists.about),
    cp(fileURLToPath(import.meta.resolve('@duckduckgo/autoconsent/rules/compact-rules.json')), new URL('lists/cookie-rules.json', out)),
    ...files.map(([name, rules]) => write(`rules/${name}.json`, rules)),
  ]);
}

