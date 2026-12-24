// What a click brings up is put beside the control that started it. This scrolls
// just far enough if it still lands out of sight, and not at all otherwise.

/** True from a move to another screen until the next click. */
let moved = false;
addEventListener('hashchange', () => (moved = true), true);
addEventListener('click', () => (moved = false), true);

export function reveal(node: Element) {
  // What was already there when the person came back stays where it is.
  if (!moved) node.scrollIntoView({ block: 'nearest' });
}
