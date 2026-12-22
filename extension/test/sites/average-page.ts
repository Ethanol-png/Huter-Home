import { createHash } from 'node:crypto';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';

/**
 * How long an answer takes: 100 to 400 ms, different for every file and visit but the same for every
 * browser. With one fixed time, all files would arrive in waves, and a few milliseconds could cost
 * a whole wave or nothing.
 */
const latency = (address: string) => 100 + (createHash('md5').update(address).digest().readUInt16LE() % 300);

/**
 * Stands in for an ordinary page: 70 requests to 11 hosts, some only found after others have
 * loaded, a few hundred elements and some work for the processor. It loads in about a second and a half.
 * The middle page on the web makes 77 requests (https://almanac.httparchive.org/en/2025/page-weight)
 * and takes longer than that in HTTP Archive's tests.
 *
 * None of the files is on a list, because a blocked file would make the page faster and hide what
 * the checks cost.
 */
const page = (visit: string) => `<!doctype html><title>Average page</title>
${Array.from({ length: 10 }, (_, i) => `<link rel="stylesheet" href="http://static${i}.site.example/style${i}.css?${visit}">`).join('')}
<body>${Array.from({ length: 400 }, (_, i) => `<div class="card"><h2>Story ${i}</h2><p>Some words about it.</p><a href="/story/${i}">Read</a></div>`).join('')}
${Array.from({ length: 20 }, (_, i) => `<script src="http://static${i % 10}.site.example/part${i}.js?${visit}"></script>`).join('')}
${Array.from({ length: 20 }, (_, i) => `<img alt="" src="http://static${i % 10}.site.example/picture${i}.svg?${visit}">`).join('')}`;
const PART = `for (let end = performance.now() + 10; performance.now() < end;);
if (document.currentScript.src.includes('part1')) { const more = new Image(); more.src = document.currentScript.src.replace('.js', '-late.svg'); document.body.append(more); }`;
const PICTURE = '<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect width="40" height="40"/></svg>';

export async function averagePage(): Promise<{ port: number; close(): void }> {
  const server = createServer((request, response) => {
    const { pathname, search } = new URL(request.url ?? '/', 'http://localhost');
    const [type, body] = pathname.endsWith('.css')
      ? ['text/css', '.card { padding: 4px }']
      : pathname.endsWith('.js')
        ? ['text/javascript', PART]
        : pathname.endsWith('.svg')
          ? ['image/svg+xml', PICTURE]
          : ['text/html', page(pathname.slice(1))];
    setTimeout(() => response.writeHead(200, { 'content-type': type, 'cache-control': 'no-store' }).end(body), latency(pathname + search));
  });
  await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
  return {
    port: (server.address() as AddressInfo).port,
    close: () => {
      server.closeAllConnections();
      server.close();
    },
  };
}
