/**
 * Page load and memory budgets, measured on the build in dist/. Use a build with real lists:
 * the sample lists are too small to say anything.
 */
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { chromium, expect, test, type BrowserContext } from '@playwright/test';
import { copyExtension, openOwnPage } from '../e2e/fixtures.ts';

const ROUNDS = 40;
const MAX_SLOWDOWN = 0.05;
const MAX_MEMORY_MB = 100;

/** How long the stand-in for a real site takes to answer. A quick connection to a nearby server. */
const LATENCY_MS = 60;

/**
 * A page like an average one: 60 files from 10 hosts, some only found after others have loaded, a
 * few hundred elements and some work for the processor. None of the files is on a list, because a
 * blocked file would make the page faster and hide what the checks cost.
 */
const PAGE = `<!doctype html><title>Average page</title>
${Array.from({ length: 10 }, (_, i) => `<link rel="stylesheet" href="http://static${i}.site.example/style${i}.css">`).join('')}
<body>${Array.from({ length: 400 }, (_, i) => `<div class="card"><h2>Story ${i}</h2><p>Some words about it.</p><a href="/story/${i}">Read</a></div>`).join('')}
${Array.from({ length: 20 }, (_, i) => `<script src="http://static${i % 10}.site.example/part${i}.js"></script>`).join('')}
${Array.from({ length: 20 }, (_, i) => `<img alt="" src="http://static${i % 10}.site.example/picture${i}.svg">`).join('')}`;
const PART = `for (let end = performance.now() + 5; performance.now() < end;);
if (document.currentScript.src.includes('part1')) { const more = new Image(); more.src = document.currentScript.src.replace('.js', '-late.svg'); document.body.append(more); }`;
const PICTURE = '<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect width="40" height="40"/></svg>';

async function startServer() {
  const server = createServer((request, response) => {
    const path = request.url ?? '/';
    const [type, body] = path.endsWith('.css')
      ? ['text/css', '.card { padding: 4px }']
      : path.endsWith('.js')
        ? ['text/javascript', PART]
        : path.endsWith('.svg')
          ? ['image/svg+xml', PICTURE]
          : ['text/html', PAGE];
    setTimeout(() => response.writeHead(200, { 'content-type': type, 'cache-control': 'no-store' }).end(body), LATENCY_MS);
  });
  await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
  return server;
}

function launch(port: number, extension?: string): Promise<BrowserContext> {
  const browser = process.env.GUARD_BROWSER;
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
  const server = await startServer();
  const { port } = server.address() as AddressInfo;
  const extension = await copyExtension();
  const without = await launch(port);
  const withGuard = await launch(port, extension.folder);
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
    server.closeAllConnections();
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
