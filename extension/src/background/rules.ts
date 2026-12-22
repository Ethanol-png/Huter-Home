import { readSettings, type Settings } from '../lib/settings.ts';

/** Rule priorities. The packaged lists use 1 and 2 (trackers), 20 (miners) and 50 (danger list). */
const PRIORITY = { pausedSite: 10, allowedSite: 100 } as const;
const RULE = { pausedSites: 1, allowedSites: 2 } as const;

const EVERY_KIND_OF_REQUEST = [
  'main_frame', 'sub_frame', 'stylesheet', 'script', 'image', 'font', 'object', 'xmlhttprequest', 'ping', 'media',
  'websocket', 'other',
] as chrome.declarativeNetRequest.ResourceType[];

const COOKIE_SCRIPT = 'cookies';

let queue: Promise<void> = Promise.resolve();

/** Makes the browser's rules match the settings. Runs one at a time, always from the newest settings. */
export function applySettings(): Promise<void> {
  queue = queue
    .then(async () => {
      const settings = await readSettings();
      await Promise.all([switchLists(settings), updateSites(settings), switchCookieScript(settings)]);
    })
    .catch((error: unknown) => console.error('Hüter Guard could not apply its settings', error));
  return queue;
}

async function switchLists(settings: Settings): Promise<void> {
  const lists = ['threats', 'trackers', 'miners'] as const;
  await chrome.declarativeNetRequest.updateEnabledRulesets({
    enableRulesetIds: lists.filter((list) => settings[list]),
    disableRulesetIds: lists.filter((list) => !settings[list]),
  });
}

async function updateSites({ allowed, paused }: Settings): Promise<void> {
  const allow = 'allow' as chrome.declarativeNetRequest.RuleActionType;
  const addRules: chrome.declarativeNetRequest.Rule[] = [];
  if (allowed.length > 0) {
    addRules.push({
      id: RULE.allowedSites,
      priority: PRIORITY.allowedSite,
      action: { type: allow },
      condition: { requestDomains: allowed, resourceTypes: EVERY_KIND_OF_REQUEST },
    });
  }
  if (paused.length > 0) {
    addRules.push({
      id: RULE.pausedSites,
      priority: PRIORITY.pausedSite,
      action: { type: allow },
      condition: { initiatorDomains: paused },
    });
  }
  await chrome.declarativeNetRequest.updateDynamicRules({ removeRuleIds: Object.values(RULE), addRules });
}

/** The cookie banner script is only on pages at all while its switch is on. */
async function switchCookieScript({ cookies, paused }: Settings): Promise<void> {
  const registered = await chrome.scripting.getRegisteredContentScripts({ ids: [COOKIE_SCRIPT] });
  if (registered.length > 0) await chrome.scripting.unregisterContentScripts({ ids: [COOKIE_SCRIPT] });
  if (!cookies) return;
  await chrome.scripting.registerContentScripts([
    {
      id: COOKIE_SCRIPT,
      js: ['content/cookies.js'],
      matches: ['http://*/*', 'https://*/*'],
      excludeMatches: paused.flatMap((site) => [`*://${site}/*`, `*://*.${site}/*`]),
      allFrames: true,
      runAt: 'document_idle',
      persistAcrossSessions: true,
    },
  ]);
}
