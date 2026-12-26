import type { ScoreDay } from './bindings/trust/ScoreDay';

/** The newest days of the history that the line shows. */
const SHOWN = 30;

const day = (at: string) => new Date(at).toLocaleDateString('en', { day: 'numeric', month: 'long' });

/** A sentence and a line in a 100 by 32 box, or nothing before there are two days. */
export function trend(history: readonly ScoreDay[]): { says: string; points: string } | null {
  const days = history.slice(-SHOWN);
  const first = days[0];
  const last = days.at(-1);
  if (!first || !last || days.length < 2) return null;
  const change = last.score - first.score;
  const since = `since ${day(first.at)}`;
  const says =
    change > 0
      ? `Up ${change} ${since}, to ${last.score}.`
      : change < 0
        ? `Down ${-change} ${since}, to ${last.score}.`
        : `${last.score}, the same as on ${day(first.at)}.`;
  // Evenly spaced by day with a result; the sentence carries the dates.
  const points = days
    .map((d, i) => `${((i * 100) / (days.length - 1)).toFixed(1)},${(32 - (d.score * 32) / 100).toFixed(1)}`)
    .join(' ');
  return { says, points };
}
