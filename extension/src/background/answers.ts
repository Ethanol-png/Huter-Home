import { normaliseHost, parseWebUrl, siteOf } from '../lib/hosts.ts';
import type { Request, Requests, RequestType } from '../lib/messages.ts';
import { readSettings, withoutSite, withSite, writeSettings } from '../lib/settings.ts';
import { answerCookieScript } from './cookies.ts';
import { firstPasswordField } from './login-hint.ts';
import { warningShown } from './navigation.ts';
import { applySettings } from './rules.ts';
import { isAllowed, judge } from './verdict.ts';

type Sender = chrome.runtime.MessageSender;
type Answers = { [T in RequestType]: (ask: Requests[T]['ask'], sender: Sender) => Promise<Requests[T]['answer']> };

const MAX_LINKS = 200;

/** Requests that change settings are only taken from Hüter Guard's own pages, never from a web page's tab. */
const OWN_PAGES_ONLY = new Set<RequestType>(['set-switch', 'allow-site', 'forget-allowed', 'pause-site', 'page-status', 'warning-shown']);

const answers: Answers = {
  async 'check-links'({ urls }) {
    const settings = await readSettings();
    return Promise.all(
      urls.slice(0, MAX_LINKS).map(async (address) => {
        const url = parseWebUrl(address);
        return url && !isAllowed(url, settings) ? judge(url, settings) : { level: 'unknown' };
      }),
    );
  },

  async 'page-status'({ url: address }) {
    const url = parseWebUrl(address);
    if (!url) return null;
    const settings = await readSettings();
    const site = siteOf(url.hostname);
    return {
      host: normaliseHost(url.hostname),
      site,
      verdict: await judge(url, settings),
      allowed: isAllowed(url, settings),
      paused: settings.paused.includes(site),
      settings,
    };
  },

  async 'warning-shown'({ url, danger }, sender) {
    return sender.tab?.id === undefined ? 1 : warningShown(sender.tab.id, url, danger);
  },

  async 'set-switch'({ name, on }) {
    await writeSettings({ [name]: on });
    await applySettings();
  },

  async 'allow-site'({ url }) {
    const parsed = parseWebUrl(url);
    if (!parsed) return;
    const { allowed } = await readSettings();
    await writeSettings({ allowed: withSite(allowed, siteOf(parsed.hostname)) });
    await applySettings();
  },

  async 'forget-allowed'({ site }) {
    const { allowed, paused } = await readSettings();
    await writeSettings({ allowed: withoutSite(allowed, site), paused: withoutSite(paused, site) });
    await applySettings();
  },

  async 'pause-site'({ url, paused: pause }) {
    const parsed = parseWebUrl(url);
    if (!parsed) return;
    const site = siteOf(parsed.hostname);
    const { paused } = await readSettings();
    await writeSettings({ paused: pause ? withSite(paused, site) : withoutSite(paused, site) });
    await applySettings();
  },

  'login-field': (_ask, sender) => firstPasswordField(sender),

  async 'login-hint-off'() {
    await writeSettings({ loginHint: false });
  },

  autoconsent: ({ message }, sender) => answerCookieScript(message, sender),
};

export async function answer(request: Request, sender: Sender): Promise<unknown> {
  if (!Object.hasOwn(answers, request?.type)) throw new Error('Unknown request');
  const fromOwnPage = sender.url?.startsWith(chrome.runtime.getURL('')) ?? false;
  if (OWN_PAGES_ONLY.has(request.type) && !fromOwnPage) throw new Error('Not allowed from a web page');
  return answers[request.type](request as never, sender);
}
