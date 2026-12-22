export type Theme = 'night' | 'paper' | 'system';

const KEY = 'hu-theme';
const light = window.matchMedia('(prefers-color-scheme: light)');

export function savedTheme(): Theme {
  const saved = localStorage.getItem(KEY);
  return saved === 'paper' || saved === 'system' ? saved : 'night';
}

export function applyTheme(theme: Theme) {
  localStorage.setItem(KEY, theme);
  const resolved = theme === 'system' ? (light.matches ? 'paper' : 'night') : theme;
  document.documentElement.dataset['theme'] = resolved;
}

light.addEventListener('change', () => {
  if (savedTheme() === 'system') applyTheme('system');
});
