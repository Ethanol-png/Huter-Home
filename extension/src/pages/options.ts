import { ask } from '../lib/messages.ts';
import { readSettings, type Switch } from '../lib/settings.ts';
import { t } from '../lib/text.ts';
import { get, listsDate, make, readAbout, setUpPage } from './page.ts';

const SWITCHES: Switch[] = ['threats', 'lookalikes', 'trackers', 'miners', 'cookies', 'search', 'loginHint'];
const AD_BLOCKER = __FIREFOX__
  ? 'https://addons.mozilla.org/firefox/addon/ublock-origin/'
  : 'https://microsoftedge.microsoft.com/addons/search/uBlock%20Origin%20Lite';

setUpPage();
document.title = `${t('settings')} · Hüter Guard`;
get('welcome').hidden = !location.search.includes('welcome');
get<HTMLAnchorElement>('ads').href = AD_BLOCKER;
get('footer').textContent = t('version', chrome.runtime.getManifest().version);
await Promise.all([showSwitches(), showSites(), showLists()]);

async function showSwitches(): Promise<void> {
  const settings = await readSettings();
  get('switches').replaceChildren(
    ...SWITCHES.map((name) => {
      const input = document.createElement('input');
      input.type = 'checkbox';
      input.setAttribute('role', 'switch');
      input.checked = settings[name];
      input.id = `switch-${name}`;
      input.addEventListener('change', () => void ask('set-switch', { name, on: input.checked }));
      const label = make('label', 'switch');
      label.append(make('strong', '', t(`switch_${name}`)), make('small', '', t(`switch_${name}_text`)), input);
      const item = make('li');
      item.append(label);
      return item;
    }),
  );
}

async function showSites(): Promise<void> {
  const { allowed, paused } = await readSettings();
  const sites = [...new Set([...allowed, ...paused])].sort();
  get('no-sites').hidden = sites.length > 0;
  get('sites').replaceChildren(
    ...sites.map((site) => {
      const forget = make('button', 'link', t('options_forget')) as HTMLButtonElement;
      forget.type = 'button';
      forget.setAttribute('aria-label', t('options_forget_site', site));
      forget.addEventListener('click', async () => {
        await ask('forget-allowed', { site });
        await showSites();
      });
      const name = make('span', '', site);
      const kinds = [allowed.includes(site) && t('options_allowed'), paused.includes(site) && t('options_paused')];
      const item = make('li');
      item.append(name, make('small', '', kinds.filter(Boolean).join(', ')), forget);
      return item;
    }),
  );
}

async function showLists(): Promise<void> {
  const about = await readAbout();
  get('lists-date').textContent = t('lists_from', listsDate(about));
  get('lists').replaceChildren(
    ...about.lists.map((list) => {
      const link = make('a', 'link', list.name) as HTMLAnchorElement;
      link.href = list.homepage;
      link.target = '_blank';
      link.rel = 'noreferrer';
      const source = list.sha256 ? `${list.version} · SHA-256 ${list.sha256}` : list.version;
      const item = make('li');
      item.append(link, make('small', '', t('options_list_facts', list.entries.toLocaleString(), list.licence)), make('span', 'source', source));
      return item;
    }),
  );
}
