import assert from 'node:assert/strict';
import { test } from 'node:test';
import { buildThreatIndex, lookupEntries, ThreatIndex } from '../../src/lib/threat-index.ts';

const index = new ThreatIndex(
  await buildThreatIndex({ phishing: ['bad.example', 'Upper.Example'], malware: ['host.example/files/evil'], scam: ['shop.example'] }),
);
const lookup = (address: string) => index.lookup(new URL(address));

test('finds listed hosts and their subdomains', async () => {
  assert.equal(await lookup('https://bad.example/'), 'phishing');
  assert.equal(await lookup('https://login.bad.example/x?y=1'), 'phishing');
  assert.equal(await lookup('http://shop.example:8080/'), 'scam');
  assert.equal(await lookup('https://upper.example/'), 'phishing');
});

test('leaves neighbours alone', async () => {
  assert.equal(await lookup('https://notbad.example/'), null);
  assert.equal(await lookup('https://bad.example.org/'), null);
  assert.equal(await lookup('https://example/'), null);
});

test('matches exact addresses and what lies below them, not the whole host', async () => {
  assert.equal(await lookup('https://host.example/files/evil'), 'malware');
  assert.equal(await lookup('https://host.example/files/evil/setup.exe?id=2'), 'malware');
  assert.equal(await lookup('https://host.example/files'), null);
  assert.equal(await lookup('https://host.example/files/evilish'), null);
  assert.equal(await lookup('https://host.example/'), null);
});

test('counts its entries', () => assert.equal(index.size, 4));

test('refuses damaged files', async () => {
  const good = await buildThreatIndex({ phishing: ['bad.example'], malware: [], scam: [] });
  assert.throws(() => new ThreatIndex(good.slice(0, good.byteLength - 8)), /damaged/);
  assert.throws(() => new ThreatIndex(new ArrayBuffer(64)), /damaged/);
  assert.throws(() => new ThreatIndex(new ArrayBuffer(0)), /damaged/);
});

test('looks up every parent host and path', () => {
  assert.deepEqual(lookupEntries(new URL('https://a.b.example/x/y?z')), [
    'a.b.example', 'a.b.example/x', 'a.b.example/x/y', 'b.example', 'b.example/x', 'b.example/x/y', 'example', 'example/x', 'example/x/y',
  ]);
});
