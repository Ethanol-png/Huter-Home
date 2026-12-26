import { describe, expect, it } from 'vitest';

import { trend } from './trend';

const on = (dayOfMonth: number, score: number) => ({ at: `2026-12-${String(dayOfMonth).padStart(2, '0')}T12:00:00Z`, score });

describe('trend', () => {
  it('says nothing until there are two days', () => {
    expect(trend([])).toBeNull();
    expect(trend([on(1, 90)])).toBeNull();
  });

  it('says which way the score went', () => {
    expect(trend([on(1, 70), on(2, 90)])?.says).toBe('Up 20 since December 1, to 90.');
    expect(trend([on(1, 90), on(2, 70)])?.says).toBe('Down 20 since December 1, to 70.');
    expect(trend([on(1, 80), on(2, 80)])?.says).toBe('80, the same as on December 1.');
  });

  it('draws full marks at the top and nothing at the bottom', () => {
    expect(trend([on(1, 0), on(2, 100)])?.points).toBe('0.0,32.0 100.0,0.0');
  });
});
