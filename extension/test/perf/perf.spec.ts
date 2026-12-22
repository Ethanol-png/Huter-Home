/**
 * Page load and memory budgets, measured on the build in dist/. Use a build with real lists:
 * the sample lists are too small to say anything.
 */
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { chromium, expect, test, type BrowserContext } from '@playwright/test';
import { copyExtension, openOwnPage } from '../e2e/fixtures.ts';
import { averagePage } from '../sites/average-page.ts';

const ROUNDS = 40;
const MAX_SLOWDOWN = 0.05;
const MAX_MEMORY_MB = 100;

function launch(port: number, extension?: string): Promise<BrowserContext> {
  const browser = process.env.HU_CHROMIUM;
  return chromium.launchPersistentContext('', {
    ...(browser ? { executablePath: browser } : { channel: 'chromium' }),
    headless: true,
    args: [
      ...(extension ? [`--disable-extensions-except=${extension}`, `--load-extension=${extension}`] : ['--disable-extensions']),
      `--host-resolver-rules=MAP *:80 127.0.0.1:${port}, MAP * ~NOTFOUND, EXCLUDE 127.0.0.1`,
      '--no-proxy-server',
    ],
  });
}

const median = (values: number[]) => values.toSorted((a, b) => a - b)[Math.floor(values.length / 2)]!;

test('pages load less than 5% slower, and Hüter Guard needs less than 100 MB', async () => {
  test.setTimeout(180_000);
  const server = await averagePage();
  const extension = await copyExtension();
  const without = await launch(server.port);
  const withGuard = await launch(server.port, extension.folder);
  try {
    const own = await openOwnPage(withGuard, extension.folder);
    await own.goto('about:blank');

    const pages = [await without.newPage(), await withGuard.newPage()];
    const times: [number[], number[]] = [[], []];
    for (let round = -3; round < ROUNDS; round++) {
      // Taking turns, so that whatever else the computer does hits both the same way.
      for (const i of round % 2 ? [0, 1] : [1, 0]) {
        const page = pages[i]!;
        await page.goto(`http://www.site.example/${round}`);
        const time = await page.evaluate(() => (performance.getEntriesByType('navigation')[0] as PerformanceNavigationTiming).loadEventEnd);
        // The first rounds only warm up.
        if (round >= 0) times[i as 0 | 1].push(time);
      }
    }
    const [plain, guarded] = [median(times[0]), median(times[1])];
    const slowdown = guarded / plain - 1;
    const memory = extensionMemory(extension.folder);
    console.log(`Page load: ${plain.toFixed(0)} ms without, ${guarded.toFixed(0)} ms with (${(slowdown * 100).toFixed(1)}%)`);
    console.log(`Memory: ${memory.toFixed(0)} MB`);
    expect(slowdown).toBeLessThan(MAX_SLOWDOWN);
    expect(memory).toBeLessThan(MAX_MEMORY_MB);
  } finally {
    await Promise.all([without.close(), withGuard.close()]);
    server.close();
    await extension.remove();
  }
});

/** Memory of the extension's own process that it doesn't share with others, plus its rules, which the browser keeps in memory. */
function extensionMemory(folder: string): number {
  const processes = execFileSync('ps', ['-eo', 'pid=,ppid=,args='], { encoding: 'utf8', maxBuffer: 1e8 })
    .split('\n')
    .map((line) => /^\s*(\d+)\s+(\d+)\s+(.*)$/.exec(line))
    .filter((match) => match !== null)
    .map(([, pid, ppid, args]) => ({ pid: Number(pid), ppid: Number(ppid), args: args! }));
  const main = processes.find(({ args }) => args.includes(`--load-extension=${folder}`) && !args.includes('--type='));
  if (!main) throw new Error('The browser is not running');
  const family = new Set([main.pid]);
  for (let size = 0; size !== family.size; ) {
    size = family.size;
    for (const { pid, ppid } of processes) if (family.has(ppid)) family.add(pid);
  }
  const own = processes.filter(({ pid, args }) => family.has(pid) && args.includes('--extension-process'));
  if (own.length === 0) throw new Error('The extension has no process');
  const kilobytes = own.reduce((sum, { pid }) => {
    const report = readFileSync(`/proc/${pid}/smaps_rollup`, 'utf8');
    return sum + Number(/^Private_Dirty:\s+(\d+)/m.exec(report)![1]) + Number(/^Private_Clean:\s+(\d+)/m.exec(report)![1]);
  }, 0);
  const rules = execFileSync('du', ['-sk', `${folder}/_metadata`], { encoding: 'utf8' });
  return (kilobytes + parseInt(rules, 10)) / 1024;
}
