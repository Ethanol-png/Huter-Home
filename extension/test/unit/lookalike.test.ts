import assert from 'node:assert/strict';
import { test } from 'node:test';
import { findLookalike, isOneEditApart, officialBrand, skeleton } from '../../src/lib/lookalike.ts';

const caught: [string, string, string][] = [
  ['paypa1.com', 'PayPal', 'swapped-letters'],
  ['paypai.com', 'PayPal', 'swapped-letters'],
  ['rnicrosoft.com', 'Microsoft', 'swapped-letters'],
  ['xn--pypal-4ve.com', 'PayPal', 'swapped-letters'], // Cyrillic а
  ['g00gle.com', 'Google', 'swapped-letters'],
  ['www.arnazon.com', 'Amazon', 'swapped-letters'],
  ['facebok.com', 'Facebook', 'typo'],
  ['netflx.com', 'Netflix', 'typo'],
  ['paypal-login.com', 'PayPal', 'added-word'],
  ['secure-paypa1.com', 'PayPal', 'added-word'],
  ['commbanksecurity.com', 'CommBank', 'added-word'],
  ['auspost-redelivery.com', 'Australia Post', 'added-word'],
  ['paypal.com.account-check.example', 'PayPal', 'hidden-in-address'],
  ['www.paypal.com-verify.top', 'PayPal', 'hidden-in-address'],
  ['my.gov.au.refund-claims.info', 'myGov', 'hidden-in-address'],
  ['paypal.xyz', 'PayPal', 'odd-ending'],
];

for (const [host, brand, reason] of caught) {
  test(`${host} imitates ${brand}`, () => {
    const found = findLookalike(host);
    assert.equal(found?.brand, brand);
    assert.equal(found?.reason, reason);
  });
}

const fine = [
  'paypal.com', 'www.paypal.com', 'login.microsoftonline.com', 'amazon.com.au', 'google.co.uk', 'my.gov.au',
  'paypay.ne.jp', 'example.com', 'apple-pie-recipes.com', 'chase.org', 'stripes.com', 'slackware.com', 'zoomer.com',
  'theverge.com', 'www.paypal.com.ezproxy.library.uq.edu.au', 'hueter.de', 'müller.de', 'xn--mller-kva.de', '192.168.1.1',
  'localhost', 'someone.github.io', 'appleinsider.com', 'visahq.com', 'ing.com',
];

for (const host of fine) {
  test(`${host} raises no warning`, () => assert.equal(findLookalike(host), null));
}

test('a real site that resembles a brand can be excepted', () => {
  assert.equal(findLookalike('klara.example')?.brand, 'Klarna');
  assert.equal(findLookalike('klara.com'), null);
  assert.equal(findLookalike('www.klara.com'), null);
});

test('official sites are recognised, with their subdomains only', () => {
  assert.equal(officialBrand('checkout.paypal.com')?.name, 'PayPal');
  assert.equal(officialBrand('notpaypal.com'), null);
  assert.equal(officialBrand('paypal.com.evil.example'), null);
});

test('skeleton brings lookalike letters together', () => {
  assert.equal(skeleton('PayPаl'.toLowerCase()), skeleton('paypal'));
  assert.notEqual(skeleton('paypal'), skeleton('payroll'));
});

test('one edit apart', () => {
  for (const near of ['gogle', 'gooogle', 'goolge', 'foogle']) assert.ok(isOneEditApart(near, 'google'), near);
  for (const far of ['google', 'goggles', 'gle', 'elgoog']) assert.ok(!isOneEditApart(far, 'google'), far);
});
