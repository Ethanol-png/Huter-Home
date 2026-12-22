/** A pretend shredder for looking at the screen in a plain browser. */
import type { Offer, ShredApi } from './api';

export function sampleShredder(): ShredApi {
  const kind = new URLSearchParams(location.search).has('hard-disk') ? 'hard-disk' : 'flash';
  let number = 0;
  let stopped = false;
  return {
    pick: async (folder): Promise<Offer> => ({
      number: ++number,
      files: folder ? 214 : 1,
      bytes: folder ? 84_000_000 : 1_200_000,
      first: folder
        ? Array.from({ length: 100 }, (_, i) => `E:\\Old\\Scan ${i + 1}.pdf`)
        : ['E:\\Old passport.pdf'],
      skipped: folder ? 1 : 0,
      first_skipped: folder ? [['E:\\Old\\Huter Drive', "it's an encrypted drive or backup"]] : [],
      kind,
    }),
    run: async (_number, report) => {
      stopped = false;
      const total = 84_000_000;
      for (let i = 0; i <= 10; i++) {
        report({ done: (total * i) / 10, total });
        await new Promise((resolve) => setTimeout(resolve, 20));
        if (stopped) return { shredded: i, bytes: i * 400_000, failed: [], stopped };
      }
      return { shredded: 214, bytes: total, failed: [], stopped };
    },
    stop: async () => {
      stopped = true;
    },
  };
}
