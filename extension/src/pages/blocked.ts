import { normaliseHost, parseWebUrl, siteOf } from '../lib/hosts.ts';
import { findLookalike, type Lookalike } from '../lib/lookalike.ts';
import { ask, type WarningKind } from '../lib/messages.ts';
import { falseAlarmReport } from '../lib/report.ts';
import { t } from '../lib/text.ts';
import { THREAT_KINDS } from '../lib/threat-index.ts';
import { get, listsDate, readAbout, setUpPage } from './page.ts';

// Web pages can't open this page, only Hüter Guard can, so these come from the background.
const params = new URLSearchParams(location.search);
const url = parseWebUrl(params.get('url') ?? '');
const why = (['lookalike', ...THREAT_KINDS] as WarningKind[]).find((kind) => kind === params.get('why')) ?? 'phishing';

setUpPage();
const host = url ? normaliseHost(url.hostname) : '';
const about = await readAbout();
const lookalike = why === 'lookalike' ? findLookalike(host) : null;

if (lookalike) showLookalike(lookalike);
else {
  get('shape').classList.add('danger');
  get('title').textContent = t(`blocked_${why}_title`);
  get('means').textContent = t(`blocked_${why}_means`);
  get('did').textContent = t('blocked_did');
  get('back').classList.add('primary');
}
// Kept with this entry in the tab's history, because the answer is only right the first time.
const stepsBack: number =
  history.state?.stepsBack ?? (await ask('warning-shown', { url: params.get('url') ?? '', danger: !lookalike })) ?? 1;
history.replaceState({ stepsBack }, '');
document.title = get('title').textContent!;
get('address').textContent = host;
get('wrong').textContent = t('wrong_text', siteOf(host));
get('footer').textContent = t('lists_from', listsDate(about));

function showLookalike({ brand, officialSite, reason }: Lookalike): void {
  get('shape').classList.add('warning');
  get('title').textContent = t('lookalike_title', brand);
  get('means').textContent = `${t(`lookalike_${reason}`, brand)} ${t('lookalike_means', brand)}`;
  get('did').textContent = t('lookalike_did');
  const official = get<HTMLAnchorElement>('official');
  official.hidden = false;
  official.href = `https://${officialSite}/`;
  official.textContent = t('go_to_official', officialSite);
}

get('back').addEventListener('click', () => {
  history.go(-stepsBack);
  // Nothing to go back to, for example when a link opened in a new tab.
  setTimeout(async () => {
    const tab = await chrome.tabs.getCurrent();
    await chrome.tabs.create({});
    if (tab?.id !== undefined) await chrome.tabs.remove(tab.id);
  }, 400);
});

get('fine').addEventListener('click', async () => {
  if (!url) return;
  await ask('allow-site', { url: url.href });
  if (get<HTMLInputElement>('report').checked) {
    const report = falseAlarmReport(host, why, about.built?.slice(0, 10) ?? 'sample', chrome.runtime.getManifest().version);
    await chrome.tabs.create({ url: report, active: false });
  }
  location.replace(url.href);
});
