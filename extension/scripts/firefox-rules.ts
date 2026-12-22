/**
 * Firefox compares every request with every rule, one after the other, so thousands of address
 * filters slow pages down. This joins filters that differ only in their address into a few regular
 * expressions. Edge and Chrome have a fast index for address filters and don't need this.
 */
import type { Rule, RuleDraft } from './compile-lists.ts';

/** Firefox refuses to run very long expressions. This stays far below that. */
const FILTERS_PER_EXPRESSION = 1_000;

const SEPARATOR = '(?:[^a-z0-9_.%-]|$)';
const STARTS = {
  '||': '^[^:]+://(?:[^/?#]*\\.)?',
  '|': '^',
  '': '',
} as const;

export function joinFilters(rules: readonly Rule[]): Rule[] {
  const groups = Map.groupBy(rules, ({ priority, action, condition: { urlFilter, ...others } }) =>
    urlFilter === undefined ? '' : JSON.stringify([priority, action, others, startOf(urlFilter)]),
  );
  const joined = [...groups].flatMap(([key, group]): RuleDraft[] => {
    if (!key || group.length === 1) return group;
    const { priority, action, condition } = group[0]!;
    const { urlFilter, ...others } = condition;
    const start = startOf(urlFilter!);
    // Sorted, so that filters in one expression have as much in common as possible.
    const filters = group.map((rule) => rule.condition.urlFilter!.slice(start.length)).sort();
    return Array.from({ length: Math.ceil(filters.length / FILTERS_PER_EXPRESSION) }, (_, i) => ({
      priority,
      action,
      condition: {
        ...others,
        regexFilter: STARTS[start] + toExpression(filters.slice(i * FILTERS_PER_EXPRESSION, (i + 1) * FILTERS_PER_EXPRESSION)),
      },
    }));
  });
  return joined.map((rule, i) => ({ ...rule, id: i + 1 }));
}

function startOf(filter: string): keyof typeof STARTS {
  return filter.startsWith('||') ? '||' : filter.startsWith('|') ? '|' : '';
}

type Branches = Map<string, Branches>;

/** One expression that matches what any of the filters matches. Shared beginnings are only written, and tried, once. */
export function toExpression(filters: readonly string[]): string {
  const root: Branches = new Map();
  for (const filter of filters) {
    const parts = [...filter].map((character, i) => {
      if (character === '*') return '.*';
      if (character === '^') return SEPARATOR;
      if (character === '|' && i === filter.length - 1) return '$';
      return character.replace(/[\\^$.*+?()[\]{}|/]/, '\\$&');
    });
    let branches = root;
    for (const [i, part] of parts.entries()) {
      let next = branches.get(part);
      // "/ads" already covers "/ads.js".
      if (next?.size === 0) break;
      if (!next) branches.set(part, (next = new Map()));
      else if (i === parts.length - 1) next.clear();
      branches = next;
    }
  }
  return write(root);
}

function write(branches: Branches): string {
  const options = [...branches].map(([part, rest]) => part + write(rest));
  return options.length > 1 ? `(?:${options.join('|')})` : (options[0] ?? '');
}
