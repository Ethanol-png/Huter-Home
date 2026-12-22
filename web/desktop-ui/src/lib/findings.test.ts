import { describe, expect, it } from 'vitest';

import type { FindingView } from './bindings/FindingView';
import type { Status } from './bindings/Status';
import { count, shortList } from './findings';

const make = (id: string, status: Status) => ({ id, status }) as FindingView;

describe('shortList', () => {
  it('never drops something to fix in favour of a good result', () => {
    const list = [
      make('a', 'good'),
      make('b', 'good'),
      make('c', 'attention'),
      make('d', 'good'),
      make('e', 'urgent'),
    ];
    expect(shortList(list, 3).map((f) => f.id)).toEqual(['a', 'c', 'e']);
    expect(shortList(list, 1).map((f) => f.id)).toEqual(['e']);
  });

  it('never hides a check that failed behind good results', () => {
    const list = [make('a', 'good'), make('b', 'info'), make('c', 'unknown')];
    expect(shortList(list, 1).map((f) => f.id)).toEqual(['c']);
  });
});

describe('count', () => {
  it('uses the right word', () => {
    expect([count(0, 'thing', 'things'), count(1, 'thing', 'things')]).toEqual(['0 things', '1 thing']);
  });
});
