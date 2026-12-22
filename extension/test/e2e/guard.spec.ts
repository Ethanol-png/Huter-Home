import AxeBuilder from '@axe-core/playwright';
import type { BrowserContext, Page } from '@playwright/test';
import { expect, test, type Guard } from './fixtures.ts';

/** Opens an address that is expected to end on the block page. */
async function openBlocked(page: Page, address: string): Promise<void> {
  await page.goto(address).catch(() => undefined);
  await expect(page).toHaveURL(/\/blocked\.html\?/);
  await expect(page.getByRole('heading', { level: 1 })).not.toBeEmpty();
}

test.describe('dangerous sites', () => {
  test('a listed site is stopped before anything is sent to it', async ({ context, guard, sites }) => {
    const page = await context.newPage();
    await openBlocked(page, 'http://phishing.test/login?user=me');
    expect(page.url()).toContain(guard.id);
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('This site is known for stealing passwords');
    await expect(page.locator('#address')).toHaveText('phishing.test');
    expect(sites.requests.filter((request) => request.startsWith('phishing.test'))).toEqual([]);
  });

  for (const [kind, address] of [['malware', 'http://malware.test/'], ['scam', 'http://www.fake-shop.test/'], ['malware', 'http://hosting.test/bad/page/x']]) {
    test(`${address} is blocked as ${kind}`, async ({ context }) => {
      const page = await context.newPage();
      await openBlocked(page, address!);
      expect(new URL(page.url()).searchParams.get('why')).toBe(kind);
    });
  }

  test('the rest of a shared host still opens', async ({ context }) => {
    const page = await context.newPage();
    await page.goto('http://hosting.test/good');
    await expect(page).toHaveTitle('Hosting /good');
  });

  test('a redirect into a listed site is stopped too, and names the right site', async ({ context }) => {
    const page = await context.newPage();
    await openBlocked(page, `http://friendly.test/go?${encodeURIComponent('http://bad-login.test/')}`);
    await expect(page.locator('#address')).toHaveText('bad-login.test');
  });

  test('"Go back" returns to the page before', async ({ context }) => {
    const page = await context.newPage();
    await page.goto('http://friendly.test/start');
    await openBlocked(page, 'http://phishing.test/');
    await page.getByRole('button', { name: 'Go back' }).click();
    await expect(page).toHaveURL('http://friendly.test/start');
  });

  test('the Back button of the browser is not a trap', async ({ context, guard }) => {
    const page = await context.newPage();
    await page.goto('http://friendly.test/start');
    await openBlocked(page, 'http://phishing.test/');
    await expect.poll(() => guard.own.evaluate(async () => Object.keys(await chrome.storage.session.get()).length)).toBe(1);
    await page.evaluate(() => history.back());
    await expect(page).toHaveURL('http://friendly.test/start');
    // The next visit is stopped as before.
    await openBlocked(page, 'http://phishing.test/');
  });

  test('"Go back" closes a tab that has nothing before it', async ({ context }) => {
    const opener = await context.newPage();
    await opener.goto('http://friendly.test/');
    const [popup] = await Promise.all([context.waitForEvent('page'), opener.evaluate(() => void window.open('http://phishing.test/', '_blank', 'noopener'))]);
    await expect(popup).toHaveURL(/\/blocked\.html\?/);
    await Promise.all([popup.waitForEvent('close'), popup.getByRole('button', { name: 'Go back' }).click()]);
  });

  test('"This site is fine" opens it, remembers it and offers a report', async ({ context, guard }) => {
    const page = await context.newPage();
    await openBlocked(page, 'http://phishing.test/shop');
    await page.getByText('Did we get this wrong?').click();
    await page.getByLabel(/open a public report/).check();
    await page.getByRole('button', { name: /This site is fine/ }).click();
    await expect(page).toHaveURL('http://phishing.test/shop');
    const reports = () =>
      guard.own.evaluate(async () => (await chrome.tabs.query({})).map((tab) => tab.pendingUrl || tab.url || '').filter((url) => url.startsWith('https://github.com/')));
    await expect.poll(async () => (await reports()).length).toBe(1);
    const address = new URL((await reports())[0]!);
    expect(address.pathname).toBe('/Ethanol-png/Huter-Home/issues/new');
    expect(address.searchParams.get('title')).toBe('False alarm: phishing.test');

    await page.goto('http://phishing.test/again');
    await expect(page).toHaveTitle('phishing.test');
    // Another listed site is still blocked.
    await openBlocked(page, 'http://bad-login.test/');

    // Taking it off the exceptions blocks it again.
    await page.goto(guard.page('options.html'));
    await page.getByRole('button', { name: 'Remove phishing.test' }).click();
    await expect(page.getByText('None yet.')).toBeVisible();
    await openBlocked(page, 'http://phishing.test/');
  });

  test('switching protection off and on again works', async ({ context, guard }) => {
    const settings = await context.newPage();
    await settings.goto(guard.page('options.html'));
    await settings.getByRole('switch', { name: /Block dangerous sites/ }).uncheck();
    const page = await context.newPage();
    await expect(async () => {
      await page.goto('http://phishing.test/');
      await expect(page).toHaveTitle('phishing.test', { timeout: 500 });
    }).toPass();
    await settings.getByRole('switch', { name: /Block dangerous sites/ }).check();
    await expect(async () => {
      await page.goto('http://phishing.test/').catch(() => undefined);
      await expect(page).toHaveURL(/\/blocked\.html\?/, { timeout: 500 });
    }).toPass();
  });
});

test.describe('copied addresses', () => {
  test('a lookalike opens a warning that leads to the real site', async ({ context }) => {
    const page = await context.newPage();
    await page.goto('http://friendly.test/start');
    await openBlocked(page, 'http://paypa1.com/signin');
    await expect(page.getByRole('heading', { level: 1 })).toHaveText("This isn't the real PayPal site");
    await expect(page.getByRole('link', { name: 'Go to paypal.com' })).toHaveAttribute('href', 'https://paypal.com/');
    await page.getByRole('button', { name: 'Go back' }).click();
    await expect(page).toHaveURL('http://friendly.test/start');
  });

  test('a redirect to a lookalike is caught as well', async ({ context }) => {
    const page = await context.newPage();
    await page.goto('http://friendly.test/start');
    await openBlocked(page, `http://friendly.test/go?${encodeURIComponent('http://paypal-login.com/')}`);
    await page.getByRole('button', { name: 'Go back' }).click();
    await expect(page).toHaveURL('http://friendly.test/start');
  });

  test('saying it is fine opens it', async ({ context }) => {
    const page = await context.newPage();
    await openBlocked(page, 'http://paypal-login.com/');
    await page.getByText('Did we get this wrong?').click();
    await page.getByRole('button', { name: /This site is fine/ }).click();
    await expect(page).toHaveURL('http://paypal-login.com/');
    await expect(page).toHaveTitle('paypal-login.com');
  });
});

test.describe('trackers and miners', () => {
  const loaded = (page: Page) => page.evaluate(() => (window as unknown as { loaded: string[] }).loaded);

  test('are blocked, and exceptions in the lists are respected', async ({ context }) => {
    const page = await context.newPage();
    await page.goto('http://shop.test/');
    expect(await loaded(page)).toEqual(['tracker.test/needed.js', 'friendly.test/ok.js']);
  });

  test('can be allowed on one site from the popup, miners stay blocked', async ({ context, guard }) => {
    const page = await context.newPage();
    await page.goto('http://shop.test/');
    const popup = await openPopup(context, guard, page);
    await popup.getByRole('switch', { name: /Block trackers on this site/ }).uncheck();
    await expect(async () => {
      expect(await loaded(page)).toEqual([
        'tracker.test/t.js', 'tracker.test/needed.js', 'analytics.test/a.js', 'friendly.test/ok.js', 'friendly.test/collect-stats.js?v=1',
      ]);
    }).toPass();
  });
});

/** Opens the popup as a tab, telling it that `page` is the tab it was opened on. */
async function openPopup(context: BrowserContext, guard: Guard, page: Page): Promise<Page> {
  const tab = await guard.own.evaluate(async (url) => (await chrome.tabs.query({})).find((other) => other.url === url), page.url());
  const popup = await context.newPage();
  await popup.addInitScript((active) => {
    chrome.tabs.query = (async () => [active]) as typeof chrome.tabs.query;
  }, tab);
  await popup.goto(guard.page('popup.html'));
  return popup;
}

test.describe('popup', () => {
  for (const [address, title] of [
    ['http://friendly.test/', 'Not on any danger list'],
    ['https://www.paypal.com/', 'The real PayPal site'],
    ['http://support.test/', 'Take care on this page'],
  ] as const) {
    test(`${address}: ${title}`, async ({ context, guard }) => {
      await context.route('https://**', (route) => route.fulfill({ body: 'A page', contentType: 'text/html' }));
      const page = await context.newPage();
      await page.goto(address);
      const popup = await openPopup(context, guard, page);
      await expect(popup.getByRole('heading', { level: 1 })).toHaveText(title);
    });
  }
});

test('cookie banners are answered with no', async ({ context }) => {
  const page = await context.newPage();
  await page.goto('http://cookies.test/');
  await expect(page).toHaveTitle('rejected', { timeout: 10_000 });
});

test('cookie banners are left alone when the switch is off', async ({ context, guard }) => {
  const settings = await context.newPage();
  await settings.goto(guard.page('options.html'));
  await settings.getByRole('switch', { name: /Say no to cookie banners/ }).uncheck();
  await expect.poll(() => guard.own.evaluate(async () => (await chrome.scripting.getRegisteredContentScripts()).length)).toBe(0);
  const page = await context.newPage();
  await page.goto('http://cookies.test/');
  await page.waitForTimeout(2_000);
  await expect(page).toHaveTitle('News');
});

test('a new sign-in page gets one hint, then none', async ({ context, guard }) => {
  const page = await context.newPage();
  await page.goto('http://login.test/');
  await page.locator('#password').click();
  await expect(page.locator('hueter-hint')).toBeAttached();
  await page.reload();
  await page.locator('#password').click();
  await page.waitForTimeout(500);
  await expect(page.locator('hueter-hint')).toHaveCount(0);
  const stored = await guard.own.evaluate(() => chrome.storage.local.get());
  expect(JSON.stringify(stored)).not.toContain('login.test');
});

test('a web page cannot change settings or reach extension files', async ({ context, guard }) => {
  const page = await context.newPage();
  await page.goto('http://friendly.test/');
  const reached = await page.evaluate(
    (address) => fetch(address).then(() => 'reached', () => 'refused'),
    guard.page('blocked.html'),
  );
  expect(reached).toBe('refused');
  // What a script in a tab could send if it got hold of the extension's messaging.
  const [answer] = await guard.own.evaluate(async (url) => {
    const [tab] = (await chrome.tabs.query({})).filter((other) => other.url === url);
    const results = await chrome.scripting.executeScript({
      target: { tabId: tab!.id! },
      func: () => chrome.runtime.sendMessage({ type: 'allow-site', url: 'http://phishing.test/' }),
    });
    return results.map((result) => result.result);
  }, page.url());
  expect(answer).toBeNull();
  await openBlocked(page, 'http://phishing.test/');
});

const SEARCH_PAGES = {
  'https://www.google.com/search?q=x': (url: string) => `<div><a href="${url}"><h3>Result</h3></a></div>`,
  'https://www.bing.com/search?q=x': (url: string) =>
    `<li class="b_algo"><h2><a href="https://www.bing.com/ck/a?!&&u=a1${Buffer.from(url).toString('base64url')}&ntb=1">Result</a></h2></li>`,
  'https://duckduckgo.com/?q=x': (url: string) => `<article><h2><a href="${url}">Result</a></h2></article>`,
  'https://search.brave.com/search?q=x': (url: string) => `<div class="snippet"><a href="${url}"><div class="title">Result</div></a></div>`,
};

for (const [address, result] of Object.entries(SEARCH_PAGES)) {
  test(`results are marked on ${new URL(address).hostname}`, async ({ context }) => {
    const urls = ['http://phishing.test/', 'https://paypa1.com/', 'https://www.paypal.com/', 'https://friendly.test/'];
    await context.route(`${new URL(address).origin}/**`, (route) =>
      route.fulfill({ contentType: 'text/html', body: `<body>${urls.map(result).join('')}</body>` }),
    );
    const page = await context.newPage();
    await page.goto(address);
    await expect(page.locator('hueter-badge span')).toHaveText(['Dangerous: steals passwords', 'Not the real PayPal', 'The real PayPal']);
  });
}

test.describe('scam check', () => {
  test('explains a pasted message', async ({ context, guard }) => {
    const page = await context.newPage();
    await page.goto(guard.page('check.html'));
    await page.getByLabel('The message to check').fill('AusPost: your parcel is on hold, unpaid customs fee. Pay at http://phishing.test/pay');
    await page.getByRole('button', { name: 'Check it' }).click();
    await expect(page.getByRole('heading', { level: 2 })).toHaveText('This looks like a scam');
    await expect(page.locator('#reasons li').first()).toContainText('public danger list');
  });

  test('reads a saved email', async ({ context, guard }) => {
    const page = await context.newPage();
    await page.goto(guard.page('check.html'));
    const email = [
      'Authentication-Results: mx.home.test; dmarc=fail',
      'From: "CommBank Security" <alert@mail-9912.test>', 'To: me@home.test', 'Subject: =?utf-8?B?WW91ciBhY2NvdW50?=',
      'MIME-Version: 1.0', 'Content-Type: text/html; charset=utf-8', 'Content-Transfer-Encoding: quoted-printable', '',
      '<p>Your account is locked.</p><a href=3D"http://evil.test/">www.commbank.com.au</a><img src=3D"http://tracker.test/open.gif">',
    ].join('\r\n');
    await page.locator('#file').setInputFiles({ name: 'mail.eml', mimeType: 'message/rfc822', buffer: Buffer.from(email) });
    await expect(page.getByRole('heading', { level: 2 })).toHaveText('This looks like a scam');
    await expect(page.locator('#reasons')).toContainText('writes from an address that isn\'t theirs');
    await expect(page.locator('#reasons')).toContainText('www.commbank.com.au → evil.test');
    await expect(page.locator('#reasons')).toContainText("couldn't confirm");
    await expect(page.locator('#message')).toHaveValue(/^Your account\n/);
  });
});

for (const colorScheme of ['dark', 'light'] as const) {
  test(`every page is accessible, ${colorScheme}`, async ({ context, guard }) => {
    const page = await context.newPage();
    await page.emulateMedia({ colorScheme });
    for (const address of [
      'popup.html',
      'options.html?welcome',
      'check.html',
      'blocked.html?url=http://phishing.test/&why=phishing',
      'blocked.html?url=http://paypa1.com/&why=lookalike',
    ]) {
      await page.goto(guard.page(address));
      if (address === 'check.html') {
        await page.getByLabel('The message to check').fill('Your parcel is on hold, unpaid customs fee.');
        await page.getByRole('button', { name: 'Check it' }).click();
        await expect(page.getByRole('heading', { level: 2 })).toBeVisible();
      }
      await page.evaluate(() => document.querySelectorAll('details').forEach((details) => (details.open = true)));
      const { violations } = await new AxeBuilder({ page }).analyze();
      expect(violations.map(({ id, nodes }) => `${address} ${id}: ${nodes.map((node) => node.html).join(' ')}`)).toEqual([]);
    }
  });
}
