import { fillTexts, t } from '../lib/text.ts';

const MARK = `<svg class="mark" viewBox="0 0 42 54" width="21" height="27" aria-hidden="true">
  <path class="home" d="M0 0h12v12H0z"/><circle class="person" cx="36" cy="6" r="6"/>
  <path class="guard" d="M0 18h12v24h18V18h12v36H0z"/></svg>`;

/** Texts, theme and the logo, the same way on every page. */
export function setUpPage(): void {
  const light = matchMedia('(prefers-color-scheme: light)');
  const follow = () => (document.documentElement.dataset.theme = light.matches ? 'paper' : 'night');
  follow();
  light.addEventListener('change', follow);
  fillTexts();
  for (const brand of document.querySelectorAll('.brand')) {
    brand.insertAdjacentHTML('afterbegin', MARK);
    brand.append(t('name_short'));
  }
}

/** Finds an element that has to be there. */
export function get<T extends HTMLElement>(id: string): T {
  const element = document.getElementById(id);
  if (!element) throw new Error(`Missing #${id}`);
  return element as T;
}

/** Makes an element with text in it. Text is never read as HTML. */
export function make(tag: string, className = '', text = ''): HTMLElement {
  const element = document.createElement(tag);
  if (className) element.className = className;
  if (text) element.textContent = text;
  return element;
}

export interface About {
  sample: boolean;
  built: string | null;
  lists: { name: string; licence: string; homepage: string; entries: number; version: string; sha256: string | null }[];
}

export async function readAbout(): Promise<About> {
  return (await (await fetch('lists/about.json')).json()) as About;
}

export function listsDate(about: About): string {
  if (!about.built) return t('lists_sample');
  return new Date(about.built).toLocaleDateString(undefined, { day: 'numeric', month: 'long', year: 'numeric' });
}
