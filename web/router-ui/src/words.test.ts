import { expect, test } from 'vitest';

import { level, words } from './words';

test('a weak spot gets its words and only a button if it has a fix', () => {
  const open = { id: 'open-door', risk: 'urgent', details: { names: ['Allow-LuCI', 'x'] }, fix: { security: { close_open_doors: true } } };
  expect(words(open).means).toContain('Allow-LuCI, x');
  expect(words(open).button).toBe('Close it');
  expect(words({ ...open, fix: null }).button).toBeNull();
  const forward = { id: 'port-forwards', risk: 'info', details: { forwards: [{ name: 'Game', port: '27015', to: '192.168.1.20' }] } };
  expect(words(forward).means).toContain('Game (port 27015) leads to 192.168.1.20');
  const news = { id: 'something-new', risk: 'odd' };
  expect(words(news).means).toContain('something-new');
  expect(level(news)).toBe('attention');
});
