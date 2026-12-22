import assert from 'node:assert/strict';
import { after, before, test } from 'node:test';
import { averagePage } from '../sites/average-page.ts';
import { slowdown } from '../sites/slowdown.ts';
import { startFirefox, type Firefox } from './firefox.ts';

const ROUNDS = 18;
const MAX_SLOWDOWN = 0.05;

let server: Awaited<ReturnType<typeof averagePage>>;
const browsers: Firefox[] = [];

before(async () => {
  server = await averagePage();
  browsers.push(await startFirefox(server.port, null));
  browsers.push(await startFirefox(server.port));
  await browsers[1]!.extensionAddress();
});
after(async () => {
  await Promise.all(browsers.map((browser) => browser.close()));
  server.close();
});

test('pages load less than 5% slower', async () => {
  const times: [number[], number[]] = [[], []];
  for (let round = -3; round < ROUNDS; round++) {
    // Taking turns, so that whatever else the computer does hits both the same way.
    for (const i of round % 2 ? ([0, 1] as const) : ([1, 0] as const)) {
      const address = `http://www.site.example/${round}`;
      await browsers[i]!.open(address);
      const time = await browsers[i]!.waitFor<number>(
        `location.href === '${address}' && performance.getEntriesByType('navigation')[0].loadEventEnd`,
      );
      // The first rounds only warm up.
      if (round >= 0) times[i].push(time);
    }
  }
  const { share, text } = slowdown(...times);
  console.log(`Page load in Firefox: ${text}`);
  assert.ok(share < MAX_SLOWDOWN);
});
