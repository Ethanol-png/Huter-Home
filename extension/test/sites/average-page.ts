import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';

/** How long every answer takes. */
const LATENCY_MS = 120;

/**
 * A page with as many files as an ordinary one: 60 files from 10 hosts, some only found after
 * others have loaded, a few hundred elements and some work for the processor. It loads in under a
 * second, faster than many real pages, so the share that Hüter Guard adds is on the high side.
 *
 * None of the files is on a list, because a blocked file would make the page faster and hide what
 * the checks cost.
 */
const PAGE = `<!doctype html><title>Average page</title>
${Array.from({ length: 10 }, (_, i) => `<link rel="stylesheet" href="http://static${i}.site.example/style${i}.css">`).join('')}
<body>${Array.from({ length: 400 }, (_, i) => `<div class="card"><h2>Story ${i}</h2><p>Some words about it.</p><a href="/story/${i}">Read</a></div>`).join('')}
${Array.from({ length: 20 }, (_, i) => `<script src="http://static${i % 10}.site.example/part${i}.js"></script>`).join('')}
${Array.from({ length: 20 }, (_, i) => `<img alt="" src="http://static${i % 10}.site.example/picture${i}.svg">`).join('')}`;
const PART = `for (let end = performance.now() + 10; performance.now() < end;);
if (document.currentScript.src.includes('part1')) { const more = new Image(); more.src = document.currentScript.src.replace('.js', '-late.svg'); document.body.append(more); }`;
const PICTURE = '<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect width="40" height="40"/></svg>';

export async function averagePage(): Promise<{ port: number; close(): void }> {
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
  return {
    port: (server.address() as AddressInfo).port,
    close: () => {
      server.closeAllConnections();
      server.close();
    },
  };
}
