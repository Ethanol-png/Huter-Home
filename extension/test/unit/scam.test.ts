import assert from 'node:assert/strict';
import { test } from 'node:test';
import { senderCheck } from '../../src/lib/email-file.ts';
import { checkMessage, findLinks, type Message, type ScamReason } from '../../src/lib/scam.ts';

const listed = async (url: URL) => (url.hostname === 'bad.example' ? ('phishing' as const) : null);
const check = (message: Message | string) => checkMessage(typeof message === 'string' ? { text: message } : message, listed);

const scams: [string, ScamReason, Message | string][] = [
  ['family with a new number', 'family-new-number', 'Hi mum, I dropped my phone in the toilet. This is my new number, can you text me back asap x'],
  ['parcel fee', 'parcel-fee', 'AusPost: your parcel is on hold due to an unpaid customs fee. Pay now: https://auspost-redelivery.com/pay'],
  ['gift cards from the boss', 'asks-gift-card', "Are you at your desk? I need you to buy 5 Apple gift cards for a client and send me the codes. Keep this between us."],
  ['one-time code', 'asks-code', 'I accidentally sent my code to your number, can you send me the 6 digit code you just got?'],
  ['wallet phrase', 'asks-seed', 'MetaMask: to restore access, enter your 12-word recovery phrase on the next page.'],
  ['fake support', 'fake-support', 'WARNING! Your computer is infected with a Trojan. Do not shut down. Call Microsoft Support now: +1 (888) 555-0142'],
  ['remote control tool', 'asks-remote', 'To get your refund, please download AnyDesk and read us the number on the screen.'],
  ['extortion', 'extortion', 'I hacked your device and recorded you with your webcam. Send $900 in Bitcoin or I send the video to all your contacts.'],
  ['job offer', 'easy-job', 'Hi! We have part-time remote work, simple tasks, 45 minutes. Earn 300 to 800 AUD per day. Contact us on WhatsApp.'],
  ['listed link', 'link-listed', 'See your invoice at bad.example/invoice'],
  ['copied address', 'link-lookalike', 'Sign in at https://paypa1.com/ to continue'],
  ['link that lies', 'link-mismatch', { text: 'Your statement is ready.', links: [{ href: 'https://evil.example/x', text: 'www.commbank.com.au' }] }],
  ['sender that lies', 'sender-brand', { text: 'Your account needs attention.', fromName: 'PayPal Service', fromAddress: 'help@mail-0291.example' }],
  ['program as a document', 'file-double', { text: 'Invoice attached', attachments: ['invoice.pdf.exe'] }],
];

for (const [name, reason, message] of scams) {
  test(`scam: ${name}`, async () => {
    const { verdict, findings } = await check(message);
    assert.ok(findings.some((finding) => finding.reason === reason), JSON.stringify(findings));
    assert.equal(verdict, 'scam', JSON.stringify(findings));
  });
}

const honest: [string, Message | string][] = [
  ['bank advice', 'Reminder: we will never ask you to share your password or PIN, and never send a code to anyone who calls you.'],
  ['one-time code notice', 'Your Google verification code is 402913. Do not share this code with anyone.'],
  ['parcel arriving', 'Your parcel from Bunnings arrives today between 1pm and 3pm. Track it at https://auspost.com.au/mypost/track/'],
  ['friend', 'Hey, are we still on for dinner at 7? I got mum a new phone for Christmas so she can join by video.'],
  ['work', { text: 'Hi team, the minutes are attached. Next meeting is on Thursday.', fromName: 'Sam Lee', fromAddress: 'sam@company.example', attachments: ['minutes.docx'] }],
  ['real sender', { text: 'You sent a payment of $20.00 AUD.', fromName: 'PayPal', fromAddress: 'service@paypal.com', senderCheck: 'pass' }],
  ['newsletter', { text: 'Our summer sale starts today.', links: [{ href: 'https://shop.example/sale', text: 'Shop the sale' }, { href: 'https://shop.example/', text: 'shop.example' }] }],
];

for (const [name, message] of honest) {
  test(`honest: ${name}`, async () => {
    const { verdict, findings } = await check(message);
    assert.equal(verdict, 'nothing', JSON.stringify(findings));
  });
}

test('one weak sign alone says nothing, a few together say be careful', async () => {
  assert.equal((await check('Please reply as soon as possible.')).verdict, 'nothing');
  assert.equal((await check('Your account has been suspended. Act now.')).verdict, 'careful');
});

test('finds links with and without https', () => {
  assert.deepEqual(
    findLinks('Go to https://a.example/x?y=1, or b.example/z. Mail me@c.example or see section 1.2/3').map(({ href }) => href),
    ['https://a.example/x?y=1', 'https://b.example/z'],
  );
});

test('a sender cannot vouch for itself', () => {
  const header = (value: string) => ({ key: 'authentication-results', value });
  assert.equal(senderCheck([header('mx.example; dmarc=fail (p=reject)'), header('fake; dmarc=pass')]), 'fail');
  assert.equal(senderCheck([header('mx.example; spf=pass; dmarc=pass')]), 'pass');
  assert.equal(senderCheck([]), 'unknown');
});

test('long hostile text is checked quickly', async () => {
  const start = performance.now();
  await check('hi mum '.repeat(5_000) + 'your account '.repeat(5_000) + 'recorded webcam '.repeat(5_000) + 'congratulations '.repeat(5_000));
  assert.ok(performance.now() - start < 1_500, `took ${performance.now() - start} ms`);
});
