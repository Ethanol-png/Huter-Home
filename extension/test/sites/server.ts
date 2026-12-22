import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';

const page = (title: string, body: string) =>
  `<!doctype html><html lang="en"><meta charset="utf-8"><title>${title}</title><body><h1>${title}</h1>${body}</body></html>`;

/** Harmless stand-ins for real sites, all on one local server and told apart by host name. */
const PAGES: Record<string, (path: string) => string> = {
  'shop.test': () =>
    page('Shop', '<script>window.loaded=[]</script>' +
      ['tracker.test/t.js', 'tracker.test/needed.js', 'analytics.test/a.js', 'miner.test/m.js', 'friendly.test/ok.js', 'friendly.test/collect-stats.js?v=1']
        .map((script) => `<script src="http://${script}" onload="loaded.push('${script}')"></script>`).join('')),
  'login.test': () => page('Sign in', '<form><input type="password" id="password" aria-label="Password"></form>'),
  'hosting.test': (path) => page(`Hosting ${path}`, ''),
  'support.test': () => page('Alert', '<p>Your computer is infected with a trojan. Do not shut down. Call Microsoft support now: +1 (888) 555-0142</p>'),
  'cookies.test': () =>
    // The shape of a OneTrust banner, one of the most common ones.
    page('News', `<div id="onetrust-consent-sdk"><div id="onetrust-banner-sdk" style="position:fixed;bottom:0;padding:20px;background:#eee">
      <p>We use cookies</p>
      <button id="onetrust-accept-btn-handler" onclick="choose('accepted')">Accept all</button>
      <button id="onetrust-reject-all-handler" onclick="choose('rejected')">Reject all</button></div></div>
      <script>function choose(answer){document.title=answer;document.getElementById('onetrust-banner-sdk').remove()}</script>`),
};

export interface Sites {
  port: number;
  /** Every request that reached the server, as host + path. */
  requests: string[];
  close(): void;
}

export async function startSites(): Promise<Sites> {
  const requests: string[] = [];
  const server = createServer((request, response) => {
    const host = (request.headers.host ?? '').replace(/:\d+$/, '');
    // Browsers that use this server as their proxy send the full address.
    const path = (request.url ?? '/').replace(/^http:\/\/[^/]+/, '');
    requests.push(host + path);
    if (path.startsWith('/go?')) {
      response.writeHead(302, { location: decodeURIComponent(path.slice(4)) }).end();
    } else if (/\.js(\?|$)/.test(path)) {
      response.writeHead(200, { 'content-type': 'text/javascript' }).end('void 0;');
    } else {
      response.writeHead(200, { 'content-type': 'text/html' });
      response.end(PAGES[host]?.(path) ?? page(host, ''));
    }
  });
  // A browser asking the proxy for an https site: there are none here.
  server.on('connect', (_request, socket) => socket.destroy());
  await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
  return {
    port: (server.address() as AddressInfo).port,
    requests,
    close: () => {
      server.closeAllConnections();
      server.close();
    },
  };
}
