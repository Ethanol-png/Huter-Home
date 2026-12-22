import { modules, type ModuleId } from './modules';

export type Page = 'overview' | 'to-fix' | 'undo' | 'helper' | 'settings' | ModuleId;

const PAGES: ReadonlySet<string> = new Set([
  'overview',
  'to-fix',
  'undo',
  'helper',
  'settings',
  ...modules.map((m) => m.id),
]);

export function parse(hash: string): Page {
  const name = hash.replace(/^#\/?/, '');
  return PAGES.has(name) ? (name as Page) : 'overview';
}

class Route {
  page = $state<Page>(parse(location.hash));

  constructor() {
    window.addEventListener('hashchange', () => {
      this.page = parse(location.hash);
    });
  }
}

export const route = new Route();

export const href = (page: Page) => `#/${page}`;
