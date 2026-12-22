import { evalSnippets, filterCompactRules, type BackgroundMessage, type Config } from '@duckduckgo/autoconsent';
import type { AutoconsentMessage } from '../lib/autoconsent.ts';
import { readSettings } from '../lib/settings.ts';
import { cookieRules } from './data.ts';

const CONFIG: Partial<Config> = {
  enabled: true,
  autoAction: 'optOut',
  enablePrehide: false,
  detectRetries: 10,
};

type SnippetId = keyof typeof evalSnippets;

/** Answers the cookie banner script (DuckDuckGo's autoconsent, bundled) in one frame. */
export async function answerCookieScript(
  message: AutoconsentMessage,
  { tab, frameId, url }: chrome.runtime.MessageSender,
): Promise<void> {
  if (tab?.id === undefined || frameId === undefined) return;
  const target = { tabId: tab.id, frameId };
  if (message.type === 'init') {
    if (!(await readSettings()).cookies) return;
    const compact = filterCompactRules(await cookieRules(), { url: url ?? message.url, mainFrame: frameId === 0 });
    await send(target, { type: 'initResp', config: CONFIG as Config, rules: { autoconsent: [], compact } });
  } else if (message.type === 'eval') {
    await send(target, { type: 'evalResp', id: message.id, result: await runSnippet(target, message.snippetId) });
  }
}

/**
 * Some consent tools can only be answered from inside the page. Only functions packaged with the
 * extension are run there, looked up by name. Code sent in the message is ignored.
 */
async function runSnippet(target: { tabId: number; frameId: number }, id: string | undefined): Promise<boolean> {
  if (!id || !Object.hasOwn(evalSnippets, id)) return false;
  const [run] = await chrome.scripting.executeScript({
    target: { tabId: target.tabId, frameIds: [target.frameId] },
    world: 'MAIN',
    func: evalSnippets[id as SnippetId] as () => unknown,
  });
  return Boolean(run?.result);
}

async function send({ tabId, frameId }: { tabId: number; frameId: number }, message: BackgroundMessage): Promise<void> {
  // The frame may have closed in the meantime.
  await chrome.tabs.sendMessage(tabId, message, { frameId }).catch(() => undefined);
}
