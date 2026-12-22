import { parseWebUrl } from '../lib/hosts.ts';
import type { Verdict } from '../lib/messages.ts';
import { readSettings } from '../lib/settings.ts';
import { isAllowed, judge } from './verdict.ts';

/**
 * When a rule blocks a page, Chromium leaves its own error page in the tab's history and Firefox
 * stays on the page before it.
 */
const ERROR_PAGE_IN_HISTORY = !__FIREFOX__;

/** The last web page that opened in each tab. Only needed for the moment until a warning opens. */
const lastOpened = new Map<number, string>();
/** Tabs with a warning on its way, and the address it is about. */
const warningFor = new Map<number, string>();

export function watchNavigation(): void {
  // Danger list: the browser has already blocked the page. All that's left is to say why. This
  // event carries the final address, also after redirects.
  chrome.webNavigation.onErrorOccurred.addListener(async ({ frameId, tabId, url }) => {
    if (frameId !== 0) return;
    const verdict = await findWarning(url);
    if (verdict?.level === 'danger') await warnOrStepBack(tabId, url, verdict);
  });

  // Lookalikes aren't on any list, so they are checked here, before the page opens if possible.
  chrome.webNavigation.onBeforeNavigate.addListener(async ({ frameId, tabId, url }) => {
    if (frameId !== 0) return;
    const verdict = await findWarning(url);
    if (verdict?.level === 'warning') await warnOrStepBack(tabId, url, verdict);
  });
  // After a redirect, or when the page was faster than the check.
  chrome.webNavigation.onCommitted.addListener(async ({ frameId, tabId, url }) => {
    if (frameId !== 0 || !parseWebUrl(url)) return;
    lastOpened.set(tabId, url);
    const verdict = await findWarning(url);
    if (verdict?.level !== 'warning') await chrome.storage.session.remove(shownKey(tabId));
    else if (warningFor.get(tabId) !== url) await warnOrStepBack(tabId, url, verdict);
  });

  chrome.tabs.onRemoved.addListener((tabId) => {
    lastOpened.delete(tabId);
    warningFor.delete(tabId);
    void chrome.storage.session.remove(shownKey(tabId));
  });
}

/**
 * Called by a warning page when it opens. Answers how many steps back in the tab's history lead
 * to the page before the dangerous one.
 */
export async function warningShown(tabId: number, address: string, danger: boolean): Promise<number> {
  const addressInHistory = danger ? ERROR_PAGE_IN_HISTORY : lastOpened.get(tabId) === address;
  warningFor.delete(tabId);
  if (addressInHistory) await chrome.storage.session.set({ [shownKey(tabId)]: address });
  return addressInHistory ? 2 : 1;
}

/** Remembers, for as long as the browser is open, that a tab shows a warning right after the address it is about. */
const shownKey = (tabId: number) => `warning-${tabId}`;

async function findWarning(address: string): Promise<Verdict | null> {
  const url = parseWebUrl(address);
  if (!url) return null;
  const settings = await readSettings();
  if (isAllowed(url, settings)) return null;
  const verdict = await judge(url, settings);
  return verdict.level === 'danger' || verdict.level === 'warning' ? verdict : null;
}

async function warnOrStepBack(tabId: number, address: string, verdict: Verdict): Promise<void> {
  // The browser's own Back button leads from the warning to the dangerous address, which would
  // open the warning again. Going one step further is what the person wanted.
  const key = shownKey(tabId);
  const shown = (await chrome.storage.session.get(key))[key];
  if (shown === address) {
    await chrome.storage.session.remove(key);
    const wentBack = await chrome.tabs.goBack(tabId).then(() => true, () => false);
    if (wentBack) return;
  }

  warningFor.set(tabId, address);
  const page = new URL(chrome.runtime.getURL('blocked.html'));
  page.searchParams.set('url', address);
  page.searchParams.set('why', verdict.level === 'danger' ? verdict.kind : 'lookalike');
  // The tab can be gone by now, which is fine.
  await chrome.tabs.update(tabId, { url: page.href }).catch(() => undefined);
}
