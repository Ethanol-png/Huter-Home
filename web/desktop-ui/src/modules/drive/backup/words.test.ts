import { describe, expect, it } from 'vitest';

import type { Version } from './api';
import { afterCheck, afterRestore, afterRun, files, lastPart } from './words';

const version: Version = {
  made: 1_800_000_000,
  pc: 'PC',
  sources: [],
  files: 1200,
  bytes: 5_000_000,
  new_bytes: 1_000_000,
  skipped: 0,
  skipped_list: [],
};

describe('what is said after a backup', () => {
  it('only calls it good when nothing was left out and the file read back matched', () => {
    const good = afterRun({ version, tried: { path: 'a', intact: true } });
    expect(good).toMatchObject({ status: 'good' });
    expect(good.text).toContain('1,200 files');
    expect(good.text).toContain('it matched');
    expect(afterRun({ version, tried: { path: 'a', intact: false } }).status).toBe('attention');
    expect(afterRun({ version: null, tried: null }).status).toBe('info');
  });

  it('never claims that a file was read back when none was', () => {
    expect(afterRun({ version, tried: null }).text).not.toContain('matched');
  });

  it('names what was left out, and counts the rest', () => {
    const list = Array.from({ length: 30 }, (_, i): [string, string] => [`file ${i}`, 'in use']);
    const said = afterRun({ version: { ...version, skipped: 5000, skipped_list: list }, tried: null });
    expect(said.status).toBe('attention');
    expect(said.more).toHaveLength(21);
    expect(said.more?.at(-1)).toBe('And 4,980 more');
  });
});

it('a restore or check that was stopped or found damage is never called good', () => {
  const restored = { folder: 'D:\\Restored files', restored: 2, bytes: 9, failed: [], stopped: false };
  expect(afterRestore(restored).status).toBe('good');
  expect(afterRestore({ ...restored, stopped: true }).status).toBe('info');
  expect(afterRestore({ ...restored, failed: [['a', 'damaged']] }).status).toBe('attention');
  expect(afterCheck({ intact: 3, damaged: [], stopped: false }).status).toBe('good');
  expect(afterCheck({ intact: 3, damaged: [], stopped: true }).status).toBe('info');
  expect(afterCheck({ intact: 3, damaged: ['b'], stopped: true }).status).toBe('attention');
});

it('names folders by their last part', () => {
  expect(lastPart('C:\\Users\\Ada\\Documents')).toBe('Documents');
  expect(lastPart('/home/ada/Pictures/')).toBe('Pictures');
  expect(lastPart('D:\\')).toBe('D:');
  expect(files(1)).toBe('1 file');
});
