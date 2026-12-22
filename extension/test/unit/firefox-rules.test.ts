import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { Rule } from '../../scripts/compile-lists.ts';
import { joinFilters, toExpression } from '../../scripts/firefox-rules.ts';

const block = (id: number, condition: Rule['condition']): Rule => ({ id, priority: 1, action: { type: 'block' }, condition });

test('shared beginnings are written once, and longer filters that are already covered are left out', () => {
  assert.equal(toExpression(['/ads.js', '/ads/', '/track?']), '\\/(?:ads(?:\\.js|\\/)|track\\?)');
  assert.equal(toExpression(['/ads', '/ads.js']), '\\/ads');
  assert.equal(toExpression(['/ads.js', '/ads']), '\\/ads');
});

test('joined filters match the same addresses as before', () => {
  const cases: [filter: string, yes: string[], no: string[]][] = [
    ['||t.example/pixel', ['https://t.example/pixel.gif', 'http://a.t.example/PIXEL'], ['https://nott.example/pixel', 'https://x.example/?u=https://t.example/pixel']],
    ['||cdn.example^*/stats^', ['https://cdn.example/a/stats?x', 'https://cdn.example/a/stats'], ['https://cdn.example/a/statsx', 'https://cdn.example.org/a/stats']],
    ['||geo-*.example^', ['https://geo-1.example/'], ['https://geo.example/']],
    ['/collect.js?', ['https://x.example/collect.js?a=1'], ['https://x.example/collectxjs?a=1', 'https://x.example/collect.js']],
    ['.gif?track=', ['https://x.example/a.gif?track=1'], ['https://x.example/a.gif']],
    ['/end.js|', ['https://x.example/end.js'], ['https://x.example/end.js?1']],
    ['|https://start.example/', ['https://start.example/a'], ['https://x.example/?https://start.example/']],
  ];
  const padding = ['||z.example/unrelated', '/unrelated-file.js', '|https://unrelated.example/'];
  const rules = joinFilters([...cases.map(([filter]) => filter), ...padding].map((urlFilter, i) => block(i + 1, { urlFilter })));
  assert.equal(rules.length, 3);
  const isBlocked = (address: string) => rules.some(({ condition }) => new RegExp(condition.regexFilter!, 'i').test(address));
  for (const [filter, yes, no] of cases) {
    for (const address of yes) assert.ok(isBlocked(address), `${filter} should match ${address}`);
    for (const address of no) assert.ok(!isBlocked(address), `${filter} should not match ${address}`);
  }
});

test('only filters with the same conditions are joined, and other rules stay as they are', () => {
  const rules = [
    block(1, { requestDomains: ['a.example'] }),
    block(2, { urlFilter: '/one.js' }),
    block(3, { urlFilter: '/two.js' }),
    block(4, { urlFilter: '/three.js', resourceTypes: ['script'] }),
    { ...block(5, { urlFilter: '/two.js' }), priority: 2, action: { type: 'allow' as const } },
  ];
  assert.deepEqual(joinFilters(rules).map(({ id, condition }) => [id, condition]), [
    [1, { requestDomains: ['a.example'] }],
    [2, { regexFilter: '\\/(?:one\\.js|two\\.js)' }],
    [3, { urlFilter: '/three.js', resourceTypes: ['script'] }],
    [4, { urlFilter: '/two.js' }],
  ]);
});
