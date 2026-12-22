import PostalMime from 'postal-mime';
import type { Message, MessageLink } from './scam.ts';

/** Reads a saved email (.eml) into the parts the scam check looks at. */
export async function readEmailFile(file: ArrayBuffer): Promise<Message> {
  const email = await PostalMime.parse(file);
  const page = email.html ? new DOMParser().parseFromString(email.html, 'text/html') : null;
  page?.querySelectorAll('style, script').forEach((element) => element.remove());
  const links: MessageLink[] = [...(page?.querySelectorAll('a[href]') ?? [])].map((link) => ({
    href: link.getAttribute('href') ?? '',
    text: link.textContent?.trim() ?? '',
  }));
  return {
    text: [email.text, page?.body.textContent].filter(Boolean).join('\n'),
    links,
    attachments: email.attachments.map((attachment) => attachment.filename ?? '').filter(Boolean),
    senderCheck: senderCheck(email.headers),
    ...(email.subject ? { subject: email.subject } : {}),
    ...(email.from?.name ? { fromName: email.from.name } : {}),
    ...(email.from?.address ? { fromAddress: email.from.address } : {}),
    ...(email.replyTo?.[0]?.address ? { replyTo: email.replyTo[0].address } : {}),
  };
}

/** Only the first Authentication-Results header counts: a sender can add their own further down. */
export function senderCheck(headers: { key: string; value: string }[]): 'pass' | 'fail' | 'unknown' {
  const result = headers.find((header) => header.key === 'authentication-results')?.value ?? '';
  const dmarc = /\bdmarc=(\w+)/i.exec(result)?.[1]?.toLowerCase();
  return dmarc === 'pass' || dmarc === 'fail' ? dmarc : 'unknown';
}
