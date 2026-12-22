import type { WarningKind } from './messages.ts';

const NEW_ISSUE = 'https://github.com/Ethanol-png/Huter-Home/issues/new';

/**
 * A pre-filled public report about a site that was blocked by mistake. It names the site only,
 * never the full address, because addresses can hold private details. Nothing is sent until the
 * person presses GitHub's own button. The names match the fields of
 * .github/ISSUE_TEMPLATE/false-positive.yml.
 */
export function falseAlarmReport(host: string, why: WarningKind, listsDate: string, version: string): string {
  const url = new URL(NEW_ISSUE);
  url.search = new URLSearchParams({
    template: 'false-positive.yml',
    title: `False alarm: ${host}`,
    what: `Hüter Guard ${version} said: ${why}. Lists from ${listsDate}.`,
    hash: host,
  }).toString();
  return url.href;
}
