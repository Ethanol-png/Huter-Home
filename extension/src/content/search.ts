import { ask, type Verdict } from '../lib/messages.ts';
import { readSettings } from '../lib/settings.ts';
import { t } from '../lib/text.ts';
import { resultLinks } from './search-links.ts';

const STYLE = `
  :host { all: initial; display: inline-block; margin-inline-start: 8px; vertical-align: middle; }
  span { display: inline-flex; align-items: center; gap: 6px; padding: 3px 8px; border-radius: 999px;
    background: #0B0B0C; color: #fff; font: 600 12px/1.3 'Segoe UI', system-ui, sans-serif; white-space: nowrap; }
  i { width: 10px; height: 10px; flex: none; }
  .danger i { background: #FF5A50; }
  .warning i { background: #FFD400; clip-path: polygon(50% 0, 100% 100%, 0 100%); }
  .official i { background: #7FA4FF; border-radius: 50%; }
`;

const seen = new WeakSet<Element>();

async function markResults(): Promise<void> {
  const fresh = resultLinks(document, location).filter(({ title }) => !seen.has(title));
  if (fresh.length === 0) return;
  for (const { title } of fresh) seen.add(title);
  const verdicts = await ask('check-links', { urls: fresh.map(({ url }) => url) });
  verdicts?.forEach((verdict, i) => {
    const text = badgeText(verdict);
    if (text) fresh[i]?.title.append(badge(verdict.level, text));
  });
}

function badgeText(verdict: Verdict): string | null {
  switch (verdict.level) {
    case 'danger':
      return t(`badge_${verdict.kind}`);
    case 'warning':
      return t('badge_lookalike', verdict.lookalike.brand);
    case 'official':
      return t('badge_official', verdict.brand.name);
    case 'unknown':
      return null;
  }
}

function badge(level: string, text: string): HTMLElement {
  const host = document.createElement('hueter-badge');
  const root = host.attachShadow({ mode: 'open' });
  const style = document.createElement('style');
  style.textContent = STYLE;
  const pill = document.createElement('span');
  pill.className = level;
  pill.append(document.createElement('i'), text);
  root.append(style, pill);
  return host;
}

void readSettings().then(({ search }) => {
  if (!search) return;
  let waiting = false;
  const later = () => {
    if (waiting) return;
    waiting = true;
    setTimeout(() => {
      waiting = false;
      void markResults();
    }, 300);
  };
  void markResults();
  // More results load while scrolling.
  new MutationObserver(later).observe(document.body, { childList: true, subtree: true });
});
