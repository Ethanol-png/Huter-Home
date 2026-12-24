import type { FindingView } from './bindings/FindingView';
import { modules } from './modules';
import type { Page } from './route.svelte';

export interface SearchResult {
  title: string;
  where: string;
  page: Page;
  part?: string;
}

const LIMIT = 8;

/** Finds screens, features and check results by any part of their name. */
export function search(query: string, findings: readonly FindingView[]): SearchResult[] {
  const wanted = query.toLowerCase();
  if (wanted === '') return [];
  const everything: SearchResult[] = [
    ...modules.map((m) => ({ title: m.title, where: 'Screen', page: m.id })),
    ...findings.map((f) => ({
      title: f.words.title,
      where: `Result in ${titleOf(f.module)}`,
      page: f.module,
    })),
    ...modules.flatMap((m) =>
      m.features.map((f) => ({
        title: f.label,
        where: f.ready ? m.title : `${m.title}, ${f.pill?.toLowerCase() ?? 'soon'}`,
        page: m.id,
      })),
    ),
    { title: "I think I've been hacked", where: 'Help and guides', page: 'help' },
    { title: 'Help and guides', where: 'Screen', page: 'help' },
    { title: 'Undo history', where: 'Screen', page: 'undo' },
    { title: 'Settings', where: 'Screen', page: 'settings' },
    { title: 'Health report', where: 'Settings', page: 'settings', part: 'health' },
  ];
  return everything.filter((r) => r.title.toLowerCase().includes(wanted)).slice(0, LIMIT);
}

const titleOf = (id: string) => modules.find((m) => m.id === id)?.title ?? id;
