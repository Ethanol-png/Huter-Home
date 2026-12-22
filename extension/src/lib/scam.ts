import { BRANDS } from './brands.ts';
import { isIpAddress, isWithin, normaliseHost, parseWebUrl, siteOf } from './hosts.ts';
import { findLookalike, officialBrand } from './lookalike.ts';
import type { ThreatKind } from './threat-index.ts';

export interface MessageLink {
  href: string;
  /** What the link says it is, when that differs from where it goes. */
  text: string;
}

export interface Message {
  text: string;
  subject?: string;
  fromName?: string;
  fromAddress?: string;
  replyTo?: string;
  links?: MessageLink[];
  attachments?: string[];
  /** The receiving mail server's verdict on the sender, from the Authentication-Results header. */
  senderCheck?: 'pass' | 'fail' | 'unknown';
}

export type ScamReason =
  | 'link-listed' | 'link-lookalike' | 'link-mismatch' | 'link-number' | 'link-hidden-host' | 'link-shortened'
  | 'sender-brand' | 'sender-forged' | 'reply-elsewhere'
  | 'file-program' | 'file-double' | 'file-page'
  | 'asks-code' | 'asks-seed' | 'asks-gift-card' | 'asks-crypto' | 'asks-remote' | 'asks-bank-change'
  | 'family-new-number' | 'parcel-fee' | 'prize' | 'easy-job' | 'sure-investment' | 'fake-support'
  | 'extortion' | 'account-threat' | 'rush' | 'keep-secret';

export interface ScamFinding {
  reason: ScamReason;
  /** The words, address or file that triggered it, to show next to the reason. */
  detail: string;
}

export type ScamVerdict = 'scam' | 'careful' | 'nothing';

export interface ScamResult {
  verdict: ScamVerdict;
  findings: ScamFinding[];
}

/** How much each sign counts. 60 or more in total reads as a scam, 25 or more as "be careful". */
const WEIGHTS: Record<ScamReason, number> = {
  'link-listed': 100, 'link-lookalike': 80, 'link-mismatch': 60, 'link-number': 50, 'link-hidden-host': 60, 'link-shortened': 15,
  'sender-brand': 70, 'sender-forged': 50, 'reply-elsewhere': 20,
  'file-program': 60, 'file-double': 90, 'file-page': 35,
  'asks-code': 60, 'asks-seed': 90, 'asks-gift-card': 60, 'asks-crypto': 40, 'asks-remote': 60, 'asks-bank-change': 50,
  'family-new-number': 70, 'parcel-fee': 45, prize: 45, 'easy-job': 60, 'sure-investment': 50, 'fake-support': 70,
  extortion: 80, 'account-threat': 25, rush: 15, 'keep-secret': 30,
};

const SCAM_FROM = 60;
const CAREFUL_FROM = 25;

const SHORTENERS = new Set(
  'bit.ly tinyurl.com is.gd v.gd ow.ly cutt.ly rebrand.ly shorturl.at rb.gy t.ly tiny.cc bl.ink s.id qrco.de'.split(' '),
);

/** Files that run something when opened. */
const PROGRAM = /\.(exe|scr|com|pif|bat|cmd|ps1|vbs|vbe|js|jse|wsf|hta|msi|msix|jar|lnk|iso|img|vhdx?|reg|cpl|appx|apk|dmg|pkg)$/i;
const DOUBLE = /\.(pdf|docx?|xlsx?|pptx?|jpe?g|png|txt|zip)\.[a-z0-9]{2,4}$/i;
const PAGE = /\.(html?|xhtml|shtml|svg|mht(ml)?)$/i;

/** Wording rules, one sign each. */
const WORDING: [ScamReason, RegExp][] = [
  ['asks-seed', /\b(seed|recovery|secret|backup) ?phrase\b|\b(12|24|twelve|twenty.four)[- ]word (phrase|key)\b|\bprivate key\b/i],
  ['asks-code', /\b(send|tell|give|share|forward|text|read|reply with|provide)\b[^.!?\n]{0,40}\b(code|otp|pin|password|passcode)\b/i],
  ['asks-gift-card', /\b(buy|purchase|get|send|need|scratch)\b[^.!?\n]{0,60}\b(gift ?cards?|itunes cards?|steam cards?|google play cards?|vouchers? codes?)\b/i],
  ['asks-crypto', /\b(send|transfer|deposit|pay)\b[^.!?\n]{0,50}\b(bitcoin|btc|ethereum|eth|usdt|tether|crypto(currency)?)\b/i],
  ['asks-remote', /\b(install|download|open|run)\b[^.!?\n]{0,40}\b(anydesk|teamviewer|ultraviewer|rustdesk|screenconnect|quick ?assist|supremo|aeroadmin)\b/i],
  ['asks-bank-change', /\b(new|changed|updated|change[ds]? (of|our|the|to our))\b[^.!?\n]{0,30}\b(bank(ing)? (details|account)|account (details|number)|bsb|iban)\b/i],
  ['family-new-number', /\b(hi|hey|hello) (mum|mom|mummy|mommy|dad|daddy|grandma|nan|grandpa)\b[^]{0,160}\b(new|temporary|this is my|different) (number|phone|mobile|cell)\b|\b(mum|mom|dad)\b[^]{0,120}\b(phone|mobile|cell)\b[^.!?\n]{0,30}\b(broke|broken|smashed|lost|dropped|toilet|water)\b/i],
  ['parcel-fee', /\b(parcel|package|delivery|shipment|item)\b[^]{0,160}\b(fee|unpaid|customs|duty|postage|redeliver(y)?|reschedule|incomplete address|address (is )?(incorrect|missing|incomplete))\b/i],
  ['prize', /\b(you('ve| have)? (been )?(won|selected|chosen)|claim your|congratulations)\b[^]{0,120}\b(prize|reward|gift|lottery|winner|voucher|iphone|cash|jackpot)\b/i],
  ['easy-job', /\b(part[- ]?time|remote|online|work from home|simple tasks?|flexible)\b[^]{0,200}\b(per day|a day|daily|per hour|an hour|\/day)\b[^]{0,200}\b(whatsapp|telegram|text|message)\b/i],
  ['sure-investment', /\b(guaranteed|risk[- ]free|double your|100% )\b[^.!?\n]{0,50}\b(returns?|profits?|money|investment|income)\b/i],
  ['fake-support', /\b(virus|infected|trojan|spyware|hacked|malware|compromised|locked|blocked)\b[^]{0,250}\b(call|phone|dial|contact)\b[^]{0,80}(\+?\d[\d ().-]{7,}\d)/i],
  ['extortion', /\b(recorded|footage|video|webcam|camera)\b[^]{0,400}\b(bitcoin|btc|pay|send)\b[^]{0,300}\b(contacts|friends|family|everyone|publish|release|leak)\b|\b(hacked|access to) your (device|computer|webcam|camera|system)\b[^]{0,500}\b(bitcoin|btc)\b/i],
  ['account-threat', /\b(account|card|access|licen[cs]e|service|payment|membership|subscription)\b[^.!?\n]{0,50}\b(suspended|locked|limited|restricted|terminated|deactivated|closed|on hold|disabled|declined|will expire)\b|\b(arrest|warrant|legal action|prosecut\w+|court)\b/i],
  ['rush', /\b(immediately|urgent(ly)?|right away|within (the next )?\d+ ?(hours?|hrs?|minutes?|mins?)|act now|final (notice|warning|reminder)|last chance|expires? (today|soon)|as soon as possible|asap)\b/i],
  ['keep-secret', /\b(don'?t|do not) (tell|mention|share this with|inform|speak to) (anyone|anybody|your (bank|family|husband|wife|kids|children|manager))\b|\bkeep (this|it) (between us|confidential|secret|private)\b/i],
];

/** "We will never ask you to share your password" is advice, not a request. */
const ADVICE = /\b(never|won'?t|will not|don'?t|do not|not to|avoid|nobody|no one|without)\b[^.!?\n]{0,60}$/i;

export type LinkCheck = (url: URL) => Promise<ThreatKind | null>;

export async function checkMessage(message: Message, isListed: LinkCheck): Promise<ScamResult> {
  const findings = [
    ...checkWording([message.subject, message.text].filter(Boolean).join('\n')),
    ...checkSender(message),
    ...checkFiles(message.attachments ?? []),
    ...(await checkLinks([...(message.links ?? []), ...findLinks(message.text)], isListed)),
  ];
  const unique = [...new Map(findings.map((finding) => [finding.reason, finding])).values()];
  const score = unique.reduce((sum, finding) => sum + WEIGHTS[finding.reason], 0);
  return {
    verdict: score >= SCAM_FROM ? 'scam' : score >= CAREFUL_FROM ? 'careful' : 'nothing',
    findings: unique.sort((a, b) => WEIGHTS[b.reason] - WEIGHTS[a.reason]),
  };
}

function checkWording(text: string): ScamFinding[] {
  return WORDING.flatMap(([reason, pattern]) => {
    for (const match of text.matchAll(new RegExp(pattern, `${pattern.flags}g`))) {
      if (reason !== 'keep-secret' && ADVICE.test(text.slice(0, match.index))) continue;
      return [{ reason, detail: excerpt(match[0]) }];
    }
    return [];
  });
}

function checkSender(message: Message): ScamFinding[] {
  const findings: ScamFinding[] = [];
  const address = message.fromAddress?.toLowerCase() ?? '';
  const host = address.split('@').pop() ?? '';
  if (message.fromName && host) {
    const name = message.fromName.toLowerCase().replace(/[^\p{L}\p{N}]/gu, '');
    const copied = BRANDS.find(
      (brand) =>
        brand.labels.some((label) => label.length >= 5 && name.includes(label)) &&
        !brand.sites.some((site) => isWithin(host, site)),
    );
    if (copied && !officialBrand(host)) {
      findings.push({ reason: 'sender-brand', detail: `${message.fromName} <${address}>` });
    }
  }
  if (message.senderCheck === 'fail') findings.push({ reason: 'sender-forged', detail: address });
  const replyHost = message.replyTo?.toLowerCase().split('@').pop();
  if (host && replyHost && siteOf(replyHost) !== siteOf(host)) {
    findings.push({ reason: 'reply-elsewhere', detail: message.replyTo! });
  }
  return findings;
}

function checkFiles(names: string[]): ScamFinding[] {
  return names.flatMap((name): ScamFinding[] => {
    if (PROGRAM.test(name)) return [{ reason: DOUBLE.test(name) ? 'file-double' : 'file-program', detail: name }];
    return PAGE.test(name) ? [{ reason: 'file-page', detail: name }] : [];
  });
}

async function checkLinks(links: MessageLink[], isListed: LinkCheck): Promise<ScamFinding[]> {
  const findings: ScamFinding[] = [];
  for (const link of links) {
    const url = parseWebUrl(link.href);
    if (!url) continue;
    const host = normaliseHost(url.hostname);
    if (await isListed(url)) findings.push({ reason: 'link-listed', detail: host });
    const copy = findLookalike(host);
    if (copy) findings.push({ reason: 'link-lookalike', detail: `${host} (${copy.brand}: ${copy.officialSite})` });
    if (isIpAddress(host)) findings.push({ reason: 'link-number', detail: host });
    if (url.username) findings.push({ reason: 'link-hidden-host', detail: `${url.username}@${host}` });
    if (SHORTENERS.has(siteOf(host))) findings.push({ reason: 'link-shortened', detail: host });
    const shown = shownHost(link.text);
    if (shown && siteOf(shown) !== siteOf(host)) findings.push({ reason: 'link-mismatch', detail: `${shown} → ${host}` });
  }
  return findings;
}

/** The address a link shows, when its text is an address. */
function shownHost(text: string): string | null {
  const match = /^\s*(?:https?:\/\/)?((?:[a-z0-9-]+\.)+[a-z]{2,})(?:[/?#]\S*)?\s*$/i.exec(text);
  return match ? normaliseHost(match[1]!) : null;
}

/** Addresses in plain text, with or without https:// in front. */
export function findLinks(text: string): MessageLink[] {
  const pattern = /\bhttps?:\/\/[^\s<>"')\]]+|(?<![@\w.-])(?:[a-z0-9-]+\.)+[a-z]{2,}\/[^\s<>"')\]]*/gi;
  return [...text.matchAll(pattern)].slice(0, 100).map((match) => {
    const address = match[0].replace(/[.,;:!?]+$/, '');
    return { href: /^https?:/i.test(address) ? address : `https://${address}`, text: '' };
  });
}

function excerpt(text: string): string {
  const clean = text.replace(/\s+/g, ' ').trim();
  return clean.length > 90 ? `${clean.slice(0, 87)}…` : clean;
}
