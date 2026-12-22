import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  compileFilterList, compileThreats, intoFiles, mergeRules, parseAdguardRules, parseFilter, parseHosts, parsePopular,
  removePopular, withoutCoveredHosts,
} from '../../scripts/compile-lists.ts';

const block = (condition: object) => ({ priority: 1, action: { type: 'block' }, condition });

test('reads whole-site filters', () => {
  assert.deepEqual(parseFilter('||Tracker.example^'), block({ requestDomains: ['tracker.example'] }));
  assert.deepEqual(parseFilter('||t.example^$third-party,script'), block({ domainType: 'thirdParty', resourceTypes: ['script'], requestDomains: ['t.example'] }));
});

test('reads address filters and options', () => {
  assert.deepEqual(parseFilter('/Collect.js?$image,domain=a.example|~b.a.example'), block({
    initiatorDomains: ['a.example'], excludedInitiatorDomains: ['b.a.example'], resourceTypes: ['image'], urlFilter: '/collect.js?',
  }));
  assert.deepEqual(parseFilter('||x.example/Pixel$match-case'), block({ isUrlFilterCaseSensitive: true, urlFilter: '||x.example/Pixel' }));
});

test('excluding request types never starts blocking pages themselves', () => {
  assert.deepEqual(parseFilter('||t.example^$~image'), block({ excludedResourceTypes: ['image', 'main_frame'], requestDomains: ['t.example'] }));
});

test('reads exceptions with a higher priority', () => {
  assert.deepEqual(parseFilter('@@||t.example/ok.js$script'), { priority: 2, action: { type: 'allow' }, condition: { resourceTypes: ['script'], urlFilter: '||t.example/ok.js' } });
});

test('skips what it cannot express exactly', () => {
  for (const line of [
    '', '! comment', '[Adblock Plus 2.0]', 'example.com##.ad', 'example.com#@#.ad', '/ad[0-9]+/', '||x.example^$csp=script-src none',
    '||x.example^$rewrite=abp-resource:blank-js', '||x.example^$domain=shop.*', '||x.example^$popup', '||*.example^', '*', 'ab', '||tëst.example^',
  ]) assert.equal(parseFilter(line), null, line);
});

test('merges hosts into one rule and numbers rules', () => {
  const rules = mergeRules(['||b.example^', '||a.example^', '||sub.a.example^', '||c.example^$third-party', '/x.gif?'].map((line) => parseFilter(line)!));
  assert.deepEqual(rules.map(({ id }) => id), [1, 2, 3]);
  assert.deepEqual(rules[0]!.condition.requestDomains, ['a.example', 'b.example']);
  assert.deepEqual(rules[1]!.condition.requestDomains, ['c.example']);
});

test('exceptions beat blocks inside a list with its own priority', () => {
  const rules = compileFilterList('||m.example^\n@@||m.example/ok^', 20);
  assert.deepEqual(rules.map(({ action, priority }) => [action.type, priority]), [['block', 20], ['allow', 21]]);
});

test('subdomains of a listed host are redundant', () => {
  assert.deepEqual(withoutCoveredHosts(new Set(['a.example', 'x.a.example', 'xa.example'])), ['a.example', 'xa.example']);
});

test('reads host lists and drops anything else', () => {
  assert.deepEqual(parseHosts('Bad.example\r\n# note\n\nhttps://x.example/\n1.2.3.4\nnot a host\nb_c.example.\n'), ['bad.example', '1.2.3.4', 'b_c.example']);
});

test('reads only page-blocking, exact entries from AdGuard rules', () => {
  const rule = (urlFilter: string, more: object = {}, type = 'block') => ({ action: { type }, condition: { urlFilter, resourceTypes: ['main_frame'], ...more } });
  assert.deepEqual(
    parseAdguardRules(JSON.stringify([
      rule('||bad.example^'), rule('||host.example/bad/Page/^'), rule('||img.example^', { resourceTypes: ['image'] }), rule('/?track=*&key='),
      rule('||shop.example/*.shtml'), rule('||fine.example^', {}, 'allow'), rule('||x.example^', { excludedRequestDomains: ['y.x.example'] }),
      rule('||query.example/page?id=1'),
    ])),
    ['bad.example', 'host.example/bad/Page'],
  );
});

test('popular sites are never blocked as a whole', () => {
  const entries = {
    phishing: ['google.com', 'sites.google.com', 'scammer.github.io', 'www.popular.example', 'abused.popular.example', 'evil.example'],
    malware: ['google.com/bad/page'],
    scam: [],
  };
  const ranked = ['google.com', 'github.io', ...Array.from({ length: 1_000 }, (_, i) => `s${i}.example`), 'popular.example'];
  const { kept, removed } = removePopular(entries, ranked);
  assert.deepEqual(kept.phishing, ['scammer.github.io', 'abused.popular.example', 'evil.example']);
  assert.deepEqual(kept.malware, ['google.com/bad/page']);
  assert.deepEqual(removed, ['google.com', 'sites.google.com', 'www.popular.example']);
});

test('danger rules cover pages and everything on them', async () => {
  const { rules } = await compileThreats({ phishing: ['bad.example'], malware: ['host.example/x'], scam: ['a.bad.example'] });
  assert.deepEqual(rules.map(({ condition }) => condition.requestDomains ?? condition.urlFilter), [['bad.example'], '||host.example/x^']);
  assert.ok(rules.every(({ condition, action }) => condition.resourceTypes!.includes('main_frame') && action.type === 'block'));
});

test('reads popularity lists', () => {
  const popular = parsePopular('1,www.google.com\n2,google.com\n3,facebok.com\n4,\n5,example.org\n', 10);
  assert.deepEqual(popular, ['google.com', 'facebok.com', 'example.org']);
});

test('a listed site that copies a known name stays blocked, however popular it is', () => {
  const ranked = [...Array.from({ length: 1_000 }, (_, i) => `s${i}.example`), 'facebok.com', 'popular.example'];
  const { kept, removed } = removePopular({ phishing: ['facebok.com', 'popular.example'], malware: [], scam: [] }, ranked);
  assert.deepEqual(kept.phishing, ['facebok.com']);
  assert.deepEqual(removed, ['popular.example']);
});

test('spreads long lists over files small enough for every store', async () => {
  const hosts = Array.from({ length: 250_000 }, (_, i) => `a-fairly-long-name-${i}.example`);
  const { rules } = await compileThreats({ phishing: hosts, malware: ['shared.example/bad'], scam: [] });
  const files = intoFiles('threats', rules);
  assert.deepEqual([...files.keys()], ['threats-1', 'threats-2', 'threats-3']);
  for (const file of files.values()) assert.ok(JSON.stringify(file).length < 5_000_000);
  assert.deepEqual([...files.values()].flat(), rules);
  assert.equal(new Set(rules.flatMap(({ condition }) => condition.requestDomains ?? [])).size, hosts.length);
});
