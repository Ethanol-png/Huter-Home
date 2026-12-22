import { ask } from '../lib/messages.ts';
import { t } from '../lib/text.ts';

const STYLE = `
  :host { all: initial; position: fixed; right: 16px; bottom: 16px; z-index: 2147483647; }
  div { box-sizing: border-box; width: min(340px, calc(100vw - 32px)); padding: 16px; border-radius: 16px;
    border: 1px solid #77777F; background: #0B0B0C; color: #fff;
    font: 400 14px/1.5 'Segoe UI', system-ui, sans-serif; }
  strong { display: block; font-size: 16px; }
  b { font-weight: 700; color: #FFD400; overflow-wrap: anywhere; }
  p { margin: 6px 0 12px; color: #C9C9CC; }
  button { min-height: 36px; padding: 0 14px; margin-right: 8px; border: 1.5px solid #77777F; border-radius: 10px;
    background: none; color: #fff; font: 700 14px/1 'Segoe UI', system-ui, sans-serif; cursor: pointer; }
  button:first-of-type { border-color: transparent; background: #FFD400; color: #0B0B0C; }
  button:focus-visible { outline: 2px solid #FFD400; outline-offset: 2px; }
`;

/** Points the address out the first time a site asks for a password. */
async function onFocus(event: FocusEvent): Promise<void> {
  const field = event.composedPath()[0];
  if (!event.isTrusted || !(field instanceof HTMLInputElement) || field.type !== 'password') return;
  removeEventListener('focusin', onFocus, true);
  const answer = await ask('login-field', {});
  if (answer) showHint(answer.site);
}

function showHint(site: string): void {
  const host = document.createElement('hueter-hint');
  const root = host.attachShadow({ mode: 'closed' });
  const style = document.createElement('style');
  style.textContent = STYLE;
  const card = document.createElement('div');
  card.setAttribute('role', 'status');
  const title = document.createElement('strong');
  title.textContent = t('hint_title');
  const name = document.createElement('b');
  name.textContent = site;
  const text = document.createElement('p');
  text.append(t('hint_before'), ' ', name, '. ', t('hint_after'));
  const fine = document.createElement('button');
  fine.textContent = t('hint_fine');
  fine.addEventListener('click', () => host.remove());
  const never = document.createElement('button');
  never.textContent = t('hint_never');
  never.addEventListener('click', () => {
    host.remove();
    void ask('login-hint-off', {});
  });
  card.append(title, text, fine, never);
  root.append(style, card);
  document.documentElement.append(host);
}

if (window === window.top) addEventListener('focusin', onFocus, true);
