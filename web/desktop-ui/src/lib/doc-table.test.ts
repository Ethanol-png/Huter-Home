import { describe, expect, test } from 'vitest';

import crypto from '../../../../crates/hu-crypto/README.md?raw';
import architecture from '../../../../docs/architecture.md?raw';
import threats from '../../../../docs/threat-model.md?raw';
import { list, plain, table } from './doc-table';

/** The lines of a table as written, so that a row the parser loses is noticed. */
function written(markdown: string, title: string): number {
  const after = markdown.split(new RegExp(`^#+ ${title}$`, 'm'))[1] ?? '';
  const section = after.split(/^#/m)[0] ?? '';
  return section.split('\n').filter((line) => line.startsWith('|')).length - 2;
}

describe('the documents the Trust page shows', () => {
  test.each([
    [architecture, 'Network calls', 4],
    [threats, 'Threats to Hüter itself', 2],
    [crypto, 'hu-crypto', 3],
  ])('every row of a table is read (%#)', (markdown, title, width) => {
    const { rows } = table(markdown, title);
    expect(rows).toHaveLength(written(markdown, title));
    expect(rows.every((row) => row.length === width)).toBe(true);
    expect(rows.flat().join(' ')).not.toMatch(/`|\]\(/);
  });

  test('the lists of the threat model are there', () => {
    for (const title of ['What Hüter tries to protect against', "What it can't do", 'Not covered yet']) {
      expect(list(threats, title).length).toBeGreaterThan(0);
    }
    expect(list(threats, 'Not covered yet').join(' ')).toContain('it, and Hüter won\'t notice.');
  });

  test('a missing, empty or uneven table is an error', () => {
    const head = '## T\n\n| a | b |\n| --- | --- |\n';
    expect(() => table('## Other', 'T')).toThrow('no section');
    expect(() => table('## T\n\ntext', 'T')).toThrow('missing or empty');
    expect(() => table(head, 'T')).toThrow('missing or empty');
    expect(() => table(`${head}| 1 |\n`, 'T')).toThrow('filled cells');
    expect(() => table(`${head}| 1 | 2 | 3 |\n`, 'T')).toThrow('filled cells');
    expect(table(`${head}| 1 | 2 |\n\n| 3 | 4 |\n`, 'T').rows).toEqual([['1', '2'], ['3', '4']]);
    expect(() => list('## T\n', 'T')).toThrow('missing or empty');
  });

  test('links and code are reduced to their words', () => {
    expect(plain('[`a`](https://example.com) and **b** <img>')).toBe('a and b <img>');
  });
});
