import assert from 'node:assert/strict';
import { after, before, test } from 'node:test';
import { averagePage } from '../sites/average-page.ts';
import { startFirefox, type Firefox } from './firefox.ts';

const ROUNDS = 20;
const MAX_SLOWDOWN = 0.05;

let server: Awaited<ReturnType<typeof averagePage>>;
let browsers: Firefox[] = [];

before(async () => {
  server = await averagePage();
  browsers = await Promise.all([startFirefox(server.port, null), startFirefox(server.port)]);
  await browsers[1]!.extensionAddress();
});
after(async () => {
  await Promise.all(browsers.map((browser) => browser.close()));
  server.close();
});

test('pages load less than 5% slower', async () => {
  const times: number[][] = [[], []];
  for (let round = -3; round < ROUNDS; round++) {
    // Taking turns, so that whatever else the computer does hits both the same way.
    for (const i of round % 2 ? [0, 1] : [1, 0]) {
      const address = `http://www.site.example/${round}`;
      await browsers[i]!.open(address);
      const time = await browsers[i]!.waitFor<number>(
        `location.href === '${address}' && performance.getEntriesByType('navigation')[0].loadEventEnd`,
      );
      // The first rounds only warm up.
      if (round >= 0) times[i]!.push(time);
    }
  }
  const [plain, guarded] = times.map((all) => all.toSorted((a, b) => a - b)[ROUNDS / 2]!) as [number, number];
  const slowdown = guarded / plain - 1;
  console.log(`Page load in Firefox: ${plain} ms without, ${guarded} ms with (${(slowdown * 100).toFixed(1)}%)`);
  assert.ok(slowdown < MAX_SLOWDOWN);
});
