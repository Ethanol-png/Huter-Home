import type { FindingView } from './bindings/FindingView';
import type { Verdict } from './bindings/Verdict';
import type { ModuleId } from './modules';

export const needsAction = (f: FindingView) => f.status === 'attention' || f.status === 'urgent';

export const toFix = (findings: readonly FindingView[], module?: ModuleId) =>
  findings.filter((f) => needsAction(f) && (module === undefined || f.module === module));

/**
 * The findings for a short list: everything that needs action first, then the
 * rest, shown in the order the checks ran.
 */
export function shortList(findings: readonly FindingView[], length: number): FindingView[] {
  const chosen = new Set(
    [...findings.filter(needsAction), ...findings.filter((f) => !needsAction(f))].slice(0, length),
  );
  return findings.filter((f) => chosen.has(f));
}

export const count = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

export interface Headline {
  badge: string;
  kind: 'info' | 'accent' | 'danger' | 'muted';
  title: string;
}

export const headlines: Record<Verdict, Headline> = {
  'not-checked': { badge: 'Not checked', kind: 'muted', title: 'Nothing has been checked yet.' },
  partial: { badge: 'Partly checked', kind: 'accent', title: 'Some checks are missing.' },
  protected: { badge: 'Protected', kind: 'info', title: 'Your home is protected.' },
  'needs-you': { badge: 'Needs you', kind: 'danger', title: 'Something needs you now.' },
};
