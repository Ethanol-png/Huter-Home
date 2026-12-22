/** Texts live in _locales/<language>/messages.json, so a translation is one new file. */
export function t(key: string, ...values: string[]): string {
  // Message names may only hold letters, digits and underscores.
  return chrome.i18n.getMessage(key.replaceAll('-', '_'), values) || key;
}

/** Fills every element that names its text with data-t (content) or data-t-<attribute>. */
export function fillTexts(root: ParentNode = document): void {
  for (const element of root.querySelectorAll<HTMLElement>('[data-t]')) {
    element.textContent = t(element.dataset.t!);
  }
  for (const attribute of ['placeholder', 'aria-label', 'title']) {
    for (const element of root.querySelectorAll(`[data-t-${attribute}]`)) {
      element.setAttribute(attribute, t(element.getAttribute(`data-t-${attribute}`)!));
    }
  }
}
