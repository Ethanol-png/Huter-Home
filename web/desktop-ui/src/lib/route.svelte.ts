import { modules, type ModuleId } from './modules';

export type Page = 'overview' | 'to-fix' | 'undo' | 'helper' | 'help' | 'settings' | ModuleId;

const PAGES: ReadonlySet<string> = new Set([
  'overview',
  'to-fix',
  'undo',
  'helper',
  'help',
  'settings',
  ...modules.map((m) => m.id),
]);

/** `#/clean/startup` is the page `clean` with its part `startup`. */
export function parse(hash: string): { page: Page; part: string } {
  const [name = '', part = ''] = hash.replace(/^#\/?/, '').split('/');
  return PAGES.has(name) ? { page: name as Page, part } : { page: 'overview', part: '' };
}

class Route {
  #now = $state(parse(location.hash));

  page = $derived(this.#now.page);
  /** The part of the page, for screens that have several. */
  part = $derived(this.#now.part);

  constructor() {
    window.addEventListener('hashchange', () => {
      this.#now = parse(location.hash);
    });
  }
}

export const route = new Route();

export const href = (page: Page, part?: string) => (part ? `#/${page}/${part}` : `#/${page}`);
