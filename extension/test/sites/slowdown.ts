const median = (values: number[]) => values.toSorted((a, b) => a - b)[Math.floor(values.length / 2)]!;

/**
 * Compares two browsers visit by visit, because both got the same page with the same delays, and
 * takes the middle one of the differences.
 */
export function slowdown(plain: number[], guarded: number[]): { share: number; text: string } {
  const added = median(guarded.map((time, visit) => time - plain[visit]!));
  const share = added / median(plain);
  return { share, text: `${median(plain).toFixed(0)} ms without, ${added.toFixed(0)} ms more with (${(share * 100).toFixed(1)}%)` };
}
