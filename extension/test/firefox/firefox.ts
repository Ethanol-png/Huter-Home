import { spawn } from 'node:child_process';
import { setTimeout as wait } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';

const EXTENSION = fileURLToPath(new URL('../../dist/firefox', import.meta.url));

export interface Firefox {
  /** Starts opening an address, without waiting for it. */
  open(url: string): Promise<void>;
  /** Runs an expression in the open page, whether it's a website or one of Hüter Guard's own. */
  inPage<T>(expression: string): Promise<T>;
  /** Keeps running the expression until it gives a value that isn't false or empty. */
  waitFor<T>(expression: string): Promise<T>;
  /** The address of the first page of the extension that is open, up to the file name. */
  extensionAddress(): Promise<string>;
  close(): Promise<void>;
}

/**
 * Starts Firefox with the extension, through geckodriver's plain HTTP interface.
 *
 * GECKODRIVER and FIREFOX say where the programs are, if they aren't on the PATH. WebDriver can't
 * look into extension pages, so everything goes through Firefox's own window instead.
 */
export async function startFirefox(proxyPort: number, extension: string | null = EXTENSION): Promise<Firefox> {
  const driver = spawn(process.env.GECKODRIVER ?? 'geckodriver', ['--port', '0', '--websocket-port', '0', '--allow-system-access'], {
    stdio: ['ignore', 'pipe', 'inherit'],
  });
  const port = await new Promise<string>((resolve, reject) => {
    let output = '';
    driver.on('error', reject);
    driver.on('exit', () => reject(new Error(`geckodriver stopped: ${output}`)));
    driver.stdout.on('data', (data) => {
      output += data;
      const found = /Listening on 127\.0\.0\.1:(\d+)/.exec(output);
      if (found) resolve(found[1]!);
    });
  });

  let session = '';
  async function send<T>(method: string, path: string, body?: object): Promise<T> {
    const response = await fetch(`http://127.0.0.1:${port}/session${session}${path}`, {
      method,
      ...(body && { body: JSON.stringify(body), headers: { 'content-type': 'application/json' } }),
    });
    const { value } = (await response.json()) as { value: T & { error?: string; message?: string } };
    if (!response.ok) throw new Error(`${value.error}: ${value.message}`);
    return value;
  }

  const proxy = `127.0.0.1:${proxyPort}`;
  const { sessionId } = await send<{ sessionId: string }>('POST', '', {
    capabilities: {
      alwaysMatch: {
        browserName: 'firefox',
        // Nothing in these tests may reach the internet, so the local server answers everything.
        proxy: { proxyType: 'manual', httpProxy: proxy, sslProxy: proxy },
        'moz:firefoxOptions': {
          args: ['-headless'],
          ...(process.env.FIREFOX && { binary: process.env.FIREFOX }),
        },
      },
    },
  }).catch((error: unknown) => {
    driver.kill();
    throw error;
  });
  session = `/${sessionId}`;
  const close = async () => {
    await send('DELETE', '');
    driver.kill();
  };
  try {
    await send('POST', '/moz/context', { context: 'chrome' });
    if (extension) await send('POST', '/moz/addon/install', { path: extension, temporary: true });
  } catch (error) {
    await close();
    throw error;
  }

  const run = <T>(script: string, ...args: unknown[]) => send<T>('POST', '/execute/async', { script, args });

  const firefox: Firefox = {
    open: (url) =>
      run(
        `const [url, done] = arguments;
        gBrowser.selectedBrowser.fixupAndLoadURIString(url, { triggeringPrincipal: Services.scriptSecurityManager.getSystemPrincipal() });
        done();`,
        url,
      ),
    async inPage<T>(expression: string) {
      const answer = await run<{ value?: T; error?: string }>(
        `const [expression, done] = arguments;
        const { messageManager } = gBrowser.selectedBrowser;
        const name = 'guard-test-' + Math.random();
        messageManager.addMessageListener(name, function answer(message) {
          messageManager.removeMessageListener(name, answer);
          done(message.data);
        });
        const script = '(async () => { try { return { value: await Cu.evalInSandbox(' + JSON.stringify(expression) + ', new Cu.Sandbox(content, { sandboxPrototype: content, wantXrays: false })) } } catch (e) { return { error: String(e) } } })()'
          + '.then((answer) => sendAsyncMessage(' + JSON.stringify(name) + ', answer))';
        messageManager.loadFrameScript('data:,' + encodeURIComponent(script), false);
        setTimeout(() => done({ error: 'no answer from the page' }), 2000);`,
        expression,
      );
      if (answer.error) throw new Error(`${answer.error} in ${expression}`);
      return answer.value as T;
    },
    async waitFor<T>(expression: string) {
      const end = Date.now() + 8_000;
      let last: unknown;
      while (Date.now() < end) {
        try {
          last = await firefox.inPage<T>(expression);
          if (last) return last as T;
        } catch (error) {
          last = error;
        }
        await wait(50);
      }
      const address = await run(`arguments[0](gBrowser.selectedBrowser.currentURI.spec)`);
      throw new Error(`Never came true at ${address}: ${expression} (last: ${last})`);
    },
    async extensionAddress() {
      for (let tries = 0; tries < 100; tries++) {
        const open = await run<string[]>(`arguments[0](gBrowser.browsers.map((browser) => browser.currentURI.spec))`);
        const own = open.find((url) => url.startsWith('moz-extension://'));
        if (own) return own.slice(0, own.lastIndexOf('/') + 1);
        await wait(50);
      }
      throw new Error('The extension opened no page');
    },
    close,
  };
  return firefox;
}
