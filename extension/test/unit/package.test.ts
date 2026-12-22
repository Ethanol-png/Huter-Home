import assert from 'node:assert/strict';
import { readdir, readFile } from 'node:fs/promises';
import { test } from 'node:test';
import { manifest, PERMISSIONS, SEARCH_PAGES } from '../../scripts/manifest.ts';

const root = new URL('../../', import.meta.url);
const read = (path: string) => readFile(new URL(path, root), 'utf8');
const messages = JSON.parse(await read('_locales/en/messages.json')) as Record<string, { message: string }>;

test('the permissions are the ones written down in docs/permissions.md', async () => {
  const documented = [...(await read('docs/permissions.md')).matchAll(/^\| `([^`]+)`/gm)].map((match) => match[1]);
  assert.deepEqual(documented.sort(), [...PERMISSIONS, 'http://*/*, https://*/*'].sort());
  for (const browser of ['chromium', 'firefox'] as const) {
    const { permissions, host_permissions } = manifest(browser, '1.0.0', []) as { permissions: string[]; host_permissions: string[] };
    assert.deepEqual(permissions, PERMISSIONS);
    assert.deepEqual(host_permissions, ['http://*/*', 'https://*/*']);
  }
});

test('web pages cannot reach any file of the extension', () => {
  assert.ok(!('web_accessible_resources' in manifest('chromium', '1.0.0', [])));
  assert.ok(SEARCH_PAGES.every((page) => page.startsWith('https://')));
});

test('no code or data comes from the internet', async () => {
  for (const folder of ['src/background/', 'src/content/', 'src/lib/', 'src/pages/']) {
    for (const file of (await readdir(new URL(folder, root))).filter((name) => /\.(ts|html|css)$/.test(name))) {
      const text = await read(folder + file);
      assert.doesNotMatch(text, /\beval\(|new Function|innerHTML|XMLHttpRequest|sendBeacon|WebSocket\(/, folder + file);
      assert.doesNotMatch(text, /(src|href)="https?:|url\(['"]?https?:|import\(['"]https?:/, folder + file);
      for (const [, argument] of text.matchAll(/\bfetch\(([^)]*)/g)) {
        assert.match(argument!, /^(chrome\.runtime\.getURL\(|'lists\/)/, `${folder}${file} fetches ${argument}`);
      }
    }
  }
});

test('every text used in a page exists, and every text is used', async () => {
  const used = new Set(['name', 'description']);
  let source = '';
  for (const folder of ['src/background/', 'src/content/', 'src/lib/', 'src/pages/']) {
    for (const file of await readdir(new URL(folder, root))) source += await read(folder + file);
  }
  for (const [, key] of source.matchAll(/data-t(?:-[a-z-]+)?="([^"]+)"/g)) used.add(key!);
  for (const [, key] of source.matchAll(/\bt\('([\w-]+)'/g)) used.add(key!);
  for (const [, a, b] of source.matchAll(/\? '(\w+)' : '(\w+)', String\(count\)/g)) used.add(a!).add(b!);
  const families: Record<string, string[]> = {};
  for (const [, prefix, suffix] of source.matchAll(/`(\w+_)\$\{[^}]+\}(\w*)`/g)) (families[prefix!] ??= []).push(suffix!);
  for (const key of used) assert.ok(messages[key.replaceAll('-', '_')], `Missing text: ${key}`);
  for (const key of Object.keys(messages)) {
    const inFamily = Object.entries(families).some(([prefix, suffixes]) => key.startsWith(prefix) && suffixes.some((suffix) => key.endsWith(suffix)));
    assert.ok(used.has(key) || inFamily, `Unused text: ${key}`);
  }
});

test('every scam sign, threat and lookalike reason has its text', async () => {
  const names = (text: string) => [...text.matchAll(/'([a-z]+(?:-[a-z]+)*)'/g)].map((match) => match[1]!.replaceAll('-', '_'));
  const scam = await read('src/lib/scam.ts');
  const lookalike = await read('src/lib/lookalike.ts');
  for (const reason of names(/export type ScamReason =([^;]+);/.exec(scam)![1]!)) assert.ok(messages[`scam_${reason}`], reason);
  for (const reason of names(/export type LookalikeReason =([^;]+);/.exec(lookalike)![1]!)) assert.ok(messages[`lookalike_${reason}`], reason);
  for (const kind of ['phishing', 'malware', 'scam']) {
    for (const key of [`blocked_${kind}_title`, `blocked_${kind}_means`, `badge_${kind}`]) assert.ok(messages[key], key);
  }
});

test('texts are calm', () => {
  for (const [key, { message }] of Object.entries(messages)) {
    assert.doesNotMatch(message, /critical|at risk|!!|act now|immediately/i, key);
  }
});
