import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { destination } from '../../src/content/search-links.ts';
import { hostAndParents, isWithin, parseWebUrl, siteOf } from '../../src/lib/hosts.ts';
import { falseAlarmReport } from '../../src/lib/report.ts';

test('looks through search engine redirects', () => {
  const bing = `https://www.bing.com/ck/a?!&&p=1&u=a1${Buffer.from('https://example.com/a?b=c').toString('base64url')}&ntb=1`;
  assert.equal(destination(bing)?.href, 'https://example.com/a?b=c');
  assert.equal(destination('//duckduckgo.com/l/?uddg=https%3A%2F%2Fexample.com%2F&rut=1')?.href, 'https://example.com/');
  assert.equal(destination('/url?q=https://example.com/x&sa=U')?.href, 'https://example.com/x');
  assert.equal(destination('https://www.google.com/url?url=https://example.com/')?.href, 'https://example.com/');
  assert.equal(destination('https://example.com/url?q=https://other.example/')?.hostname, 'example.com');
});

test('ignores links that lead nowhere useful', () => {
  for (const href of ['/search?q=x', '#', 'javascript:alert(1)', 'mailto:a@example.com', 'https://www.bing.com/ck/a?u=%%%']) {
    assert.equal(destination(href), null, href);
  }
});

test('finds the registered part of a host', () => {
  assert.equal(siteOf('a.b.example.co.uk'), 'example.co.uk');
  assert.equal(siteOf('Someone.GitHub.io'), 'someone.github.io');
  assert.equal(siteOf('www.someone.weebly.com'), 'someone.weebly.com');
  assert.equal(siteOf('www.weebly.com'), 'weebly.com');
  assert.equal(siteOf('bucket-1.cos.ap-bangkok.myqcloud.com'), 'bucket-1.cos.ap-bangkok.myqcloud.com');
  assert.equal(siteOf('cos.ap-bangkok.myqcloud.com'), 'myqcloud.com');
  assert.equal(siteOf('4.3.2.1.bc.googleusercontent.com'), '4.3.2.1.bc.googleusercontent.com');
  assert.equal(siteOf('10.0.0.1'), '10.0.0.1');
  assert.equal(siteOf('localhost'), 'localhost');
  assert.deepEqual(hostAndParents('a.b.c'), ['a.b.c', 'b.c', 'c']);
  assert.ok(isWithin('a.example.com', 'example.com') && !isWithin('badexample.com', 'example.com'));
});

test('only web addresses are looked at', () => {
  assert.equal(parseWebUrl('about:blank'), null);
  assert.equal(parseWebUrl('chrome-extension://x/y.html'), null);
  assert.equal(parseWebUrl('https://example.com/')?.hostname, 'example.com');
});

test('a false alarm report names the site and nothing private', () => {
  const url = new URL(falseAlarmReport('shop.example', 'phishing', '2026-12-22', '0.1.0'));
  assert.equal(url.origin + url.pathname, 'https://github.com/Ethanol-png/Huter-Home/issues/new');
  assert.equal(url.searchParams.get('title'), 'False alarm: shop.example');
  assert.equal(url.searchParams.get('hash'), 'shop.example');
  // The form these fields are for.
  const form = readFileSync(new URL(`../../../.github/ISSUE_TEMPLATE/${url.searchParams.get('template')}`, import.meta.url), 'utf8');
  for (const field of ['what', 'hash']) assert.ok(url.searchParams.get(field) && form.includes(`id: ${field}\n`));
});
