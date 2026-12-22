import { expect, test } from 'vitest';

import { cardText } from './card';
import { crumbs, inFolder } from './files';
import { guessTime, size, type Entry } from './api';

const file = (path: string, bytes = 1): Entry => ({ path, folder: false, size: bytes, modified: null });
const folder = (path: string): Entry => ({ path, folder: true, size: 0, modified: null });

const entries = [
  file('b.txt'),
  file('Photos/2026/cat.jpg', 5),
  file('Photos/dog.jpg', 7),
  folder('Empty'),
  file('Photos2/x'),
  file('a10'),
  file('a9'),
];

test('lists a folder with folders first and numbers in order', () => {
  expect(inFolder(entries, '').map((r) => r.name)).toEqual(['Empty', 'Photos', 'Photos2', 'a9', 'a10', 'b.txt']);
  expect(inFolder(entries, 'Photos').map((r) => r.path)).toEqual(['Photos/2026', 'Photos/dog.jpg']);
});

test('counts everything inside a folder', () => {
  const photos = inFolder(entries, '').find((r) => r.name === 'Photos');
  expect(photos).toMatchObject({ files: 2, size: 12, folder: true });
  expect(inFolder(entries, '').find((r) => r.name === 'Empty')).toMatchObject({ files: 0, folder: true });
});

test('knows the way back up', () => {
  expect(crumbs('')).toEqual([]);
  expect(crumbs('Photos/2026')).toEqual([
    { name: 'Photos', path: 'Photos' },
    { name: '2026', path: 'Photos/2026' },
  ]);
});

test('writes sizes and guessing times in plain words', () => {
  expect([0, 999, 1500, 32_000_000_000].map(size)).toEqual(['0 bytes', '999 bytes', '1.5 KB', '32.0 GB']);
  expect(guessTime(10)).toBe('less than an hour');
  expect(guessTime(1e30)).toBe('thousands of years');
});

test('the recovery card only names a setup key when there is one', () => {
  const card = { kind: 'drive' as const, name: 'Stick', recoveryCode: 'AAAAA-BBBBB', setupKey: null, made: 0 };
  expect(cardText(card)).toContain('AAAAA-BBBBB');
  expect(cardText(card)).toContain('1970-01-01');
  expect(cardText(card)).not.toContain('Setup key');
  expect(cardText({ ...card, setupKey: 'ABCD EFGH' })).toContain('ABCD EFGH');
});
