import assert from 'node:assert/strict';
import test from 'node:test';

import { contrast, measure, toCss } from './tokens.mjs';

test('contrast matches the WCAG reference values', () => {
  assert.equal(contrast('#000000', '#FFFFFF').toFixed(1), '21.0');
  assert.equal(contrast('#777777', '#FFFFFF').toFixed(2), '4.48');
});

test('a faint pair is reported', () => {
  const [pair] = measure({ themes: { t: { a: '#777777', b: '#FFFFFF' } }, pairs: [{ text: ['a'], on: ['b'], min: 4.5 }] });
  assert.equal(pair.ok, false);
});

test('a pair that names a missing colour is an error, not a pass', () => {
  assert.throws(() => measure({ themes: { t: { a: '#777777' } }, pairs: [{ text: ['a'], on: ['b'], min: 3 }] }), /no colour "b"/);
});

test('both themes define the same colours', async () => {
  const { default: tokens } = await import('../tokens.json', { with: { type: 'json' } });
  assert.deepEqual(Object.keys(tokens.themes.night), Object.keys(tokens.themes.paper));
  assert.match(toCss(tokens), /--hu-accent: #FFD400;/);
});
