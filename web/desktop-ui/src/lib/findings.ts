import type { FindingView } from './bindings/FindingView';
import type { Status } from './bindings/Status';
import type { Verdict } from './bindings/Verdict';
import type { ModuleId } from './modules';

export const needsAction = (f: FindingView) => f.status === 'attention' || f.status === 'urgent';

/** The same rule as `Fix::preselected` in `hu-core`: low risk, and only switching on. */
export const preselected = (f: FindingView) =>
  f.fix !== null && f.fix.risk === 'low' && ['updates', 'cleanup', 'settings'].includes(f.fix.group);

export const toFix = (findings: readonly FindingView[], module?: ModuleId) =>
  findings.filter((f) => needsAction(f) && (module === undefined || f.module === module));

/** What a short list must not leave out in favour of something else. */
const WEIGHT: Record<Status, number> = { urgent: 0, attention: 1, unknown: 2, info: 3, good: 3 };

/**
 * The findings for a short list: what needs action first, then what couldn't
 * be checked, then the rest. They are shown in the order the checks ran.
 */
export function shortList(findings: readonly FindingView[], length: number): FindingView[] {
  const chosen = new Set(
    findings.toSorted((a, b) => WEIGHT[a.status] - WEIGHT[b.status]).slice(0, length),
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
