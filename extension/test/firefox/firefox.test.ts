import assert from 'node:assert/strict';
import { after, before, beforeEach, test } from 'node:test';
import { startSites, type Sites } from '../sites/server.ts';
import { startFirefox, type Firefox } from './firefox.ts';

let sites: Sites;
let firefox: Firefox;
let own: string;

before(async () => {
  sites = await startSites();
  firefox = await startFirefox(sites.port);
  // The welcome page. Registering the cookie script is the last step of setting up.
  own = await firefox.extensionAddress();
  await firefox.open(`${own}check.html`);
  await firefox.waitFor(`chrome.scripting.getRegisteredContentScripts().then((scripts) => scripts.length === 1)`);
});
after(async () => {
  await firefox?.close();
  sites?.close();
});
beforeEach(async () => {
  await firefox.open('http://friendly.test/start');
  await at('http://friendly.test/start');
  sites.requests.length = 0;
});

const at = (address: string) => firefox.waitFor(`location.href === ${JSON.stringify(address)} && document.readyState === 'complete'`);
const heading = () => firefox.waitFor<string>(`location.pathname === '/blocked.html' && document.querySelector('h1').textContent`);
const click = (selector: string) => firefox.inPage(`void document.querySelector(${JSON.stringify(selector)}).click()`);

test('a listed site is stopped before anything is sent to it, and "Go back" leads back', async () => {
  await firefox.open('http://phishing.test/login?user=me');
  assert.equal(await heading(), 'This site is known for stealing passwords');
  assert.equal(await firefox.inPage(`document.querySelector('#address').textContent`), 'phishing.test');
  assert.deepEqual(sites.requests, []);
  await click('#back');
  await at('http://friendly.test/start');
});

test('a redirect into a listed site is stopped too', async () => {
  await firefox.open(`http://friendly.test/go?${encodeURIComponent('http://malware.test/')}`);
  assert.equal(await heading(), 'This site is known for harmful downloads');
  assert.deepEqual(sites.requests, [`friendly.test/go?${encodeURIComponent('http://malware.test/')}`]);
});

test('a copied address opens a warning, and "Go back" leads back', async () => {
  await firefox.open('http://paypa1.com/signin');
  assert.equal(await heading(), "This isn't the real PayPal site");
  await click('#back');
  await at('http://friendly.test/start');
});

test('a redirect to a copied address does too', async () => {
  await firefox.open(`http://friendly.test/go?${encodeURIComponent('http://paypal-login.com/')}`);
  assert.equal(await heading(), "This isn't the real PayPal site");
  await click('#back');
  await at('http://friendly.test/start');
});

test('"This site is fine" opens it and remembers it', async () => {
  await firefox.open('http://bad-login.test/');
  await heading();
  await click('#fine');
  await at('http://bad-login.test/');
  await firefox.open('http://bad-login.test/again');
  await at('http://bad-login.test/again');
});

test('trackers and miners are blocked, and exceptions in the lists are respected', async () => {
  await firefox.open('http://shop.test/');
  await at('http://shop.test/');
  assert.deepEqual(await firefox.inPage('loaded'), ['tracker.test/needed.js', 'friendly.test/ok.js']);
});

test('cookie banners are answered with no', async () => {
  await firefox.open('http://cookies.test/');
  assert.equal(await firefox.waitFor(`location.host === 'cookies.test' && document.title !== 'News' && document.title`), 'rejected');
});

test('a new sign-in page gets a hint', async () => {
  await firefox.open('http://login.test/');
  await at('http://login.test/');
  await firefox.inPage(`document.querySelector('#password').focus()`);
  await firefox.waitFor(`document.querySelector('hueter-hint') !== null`);
});

test('the scam check explains a pasted message', async () => {
  await firefox.open(`${own}check.html`);
  await firefox.waitFor(`document.querySelector('#message') && document.readyState === 'complete'`);
  await firefox.inPage(`void (document.querySelector('#message').value = 'Your parcel is on hold, unpaid customs fee. Pay at http://phishing.test/pay')`);
  await firefox.inPage(`document.querySelector('form').requestSubmit()`);
  assert.equal(await firefox.waitFor(`document.querySelector('h2')?.textContent`), 'This looks like a scam');
});
