import { ask, type PageStatus } from '../lib/messages.ts';
import { checkMessage, type ScamReason } from '../lib/scam.ts';
import { t } from '../lib/text.ts';
import { get, listsDate, make, readAbout, setUpPage } from './page.ts';

/** Signs that mean something on a web page. Others, such as "act now", are everywhere in honest shops. */
const PAGE_SIGNS = new Set<ScamReason>(['fake-support', 'asks-seed', 'asks-remote', 'extortion', 'asks-gift-card']);

setUpPage();
const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
const status = tab?.url ? await ask('page-status', { url: tab.url }) : null;
show(status);
get('footer').textContent = t('lists_from', listsDate(await readAbout()));
if (status && tab?.id !== undefined) {
  await Promise.all([showSigns(tab.id, status), showTrackerCount(tab.id)]);
}

function show(page: PageStatus | null): void {
  const { shape, title, note } = describe(page);
  get('shape').classList.add(shape);
  get('title').textContent = title;
  get('note').textContent = note;
  get('address').textContent = page?.host ?? '';
  if (!page) return;
  get('undo').hidden = !page.allowed;
  get('site').hidden = !page.settings.trackers;
  get<HTMLInputElement>('trackers').checked = !page.paused;
}

function describe(page: PageStatus | null): { shape: string; title: string; note: string } {
  if (!page) return { shape: 'unknown', title: t('popup_none_title'), note: t('popup_none_note') };
  const { verdict } = page;
  if (page.allowed && (verdict.level === 'danger' || verdict.level === 'warning')) {
    return { shape: 'warning', title: t('popup_allowed_title'), note: t(`popup_allowed_${verdict.level}`) };
  }
  switch (verdict.level) {
    case 'danger':
      return { shape: 'danger', title: t(`blocked_${verdict.kind}_title`), note: t(`blocked_${verdict.kind}_means`) };
    case 'warning':
      return {
        shape: 'warning',
        title: t('lookalike_title', verdict.lookalike.brand),
        note: t('lookalike_real', verdict.lookalike.officialSite),
      };
    case 'official':
      return { shape: 'official', title: t('popup_official_title', verdict.brand.name), note: t('popup_official_note') };
    case 'unknown':
      return { shape: 'unknown', title: t('popup_unknown_title'), note: t('popup_unknown_note') };
  }
}

/** Reads the page's text on this computer and looks for wording that scam pages use. */
async function showSigns(tabId: number, page: PageStatus): Promise<void> {
  if (page.verdict.level === 'official') return;
  const text = await chrome.scripting
    .executeScript({ target: { tabId }, func: () => document.body?.innerText.slice(0, 20_000) ?? '' })
    .then(([result]) => result?.result ?? '', () => '');
  const { findings } = await checkMessage({ text }, async () => null);
  const signs = findings.filter(({ reason }) => PAGE_SIGNS.has(reason));
  if (signs.length === 0) return;
  const list = get('signs');
  list.replaceChildren(...signs.map(({ reason }) => make('li', '', t(`scam_${reason}`))));
  list.hidden = false;
  if (page.verdict.level === 'unknown') {
    get('shape').className = 'status warning';
    get('title').textContent = t('popup_signs_title');
    get('note').textContent = t('popup_signs_note');
  }
}

/** Edge and Chrome can say how many requests were blocked in this tab. Firefox can't yet. */
async function showTrackerCount(tabId: number): Promise<void> {
  if (!chrome.declarativeNetRequest.getMatchedRules) return;
  const matched = await chrome.declarativeNetRequest.getMatchedRules({ tabId }).catch(() => null);
  if (!matched) return;
  const count = matched.rulesMatchedInfo.filter(({ rule }) => rule.rulesetId === 'trackers').length;
  get('tracker-count').textContent = t(count === 1 ? 'popup_tracker_one' : 'popup_tracker_count', String(count));
}

get('undo').addEventListener('click', async () => {
  if (!status) return;
  await ask('forget-allowed', { site: status.site });
  if (tab?.id !== undefined) await chrome.tabs.reload(tab.id);
  close();
});

get<HTMLInputElement>('trackers').addEventListener('change', async (event) => {
  if (!tab?.url) return;
  await ask('pause-site', { url: tab.url, paused: !(event.target as HTMLInputElement).checked });
  if (tab.id !== undefined) await chrome.tabs.reload(tab.id);
});
