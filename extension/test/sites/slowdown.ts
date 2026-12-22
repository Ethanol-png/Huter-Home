const median = (values: number[]) => values.toSorted((a, b) => a - b)[Math.floor(values.length / 2)]!;

/**
 * Compares two browsers visit by visit, because both got the same page with the same delays.
 *
 * The browser that goes second is a little slower, because the first one is still busy. They take
 * turns at that, so every two visits count as one. The middle result is the answer.
 */
export function slowdown(plain: number[], guarded: number[]): { share: number; text: string } {
  const added = guarded.map((time, visit) => time - plain[visit]!);
  const inTwos = Array.from({ length: Math.floor(added.length / 2) }, (_, i) => (added[2 * i]! + added[2 * i + 1]!) / 2);
  const share = median(inTwos) / median(plain);
  return { share, text: `${median(plain).toFixed(0)} ms without, ${median(inTwos).toFixed(0)} ms more with (${(share * 100).toFixed(1)}%)` };
}
