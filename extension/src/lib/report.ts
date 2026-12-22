import type { WarningKind } from './messages.ts';

const NEW_ISSUE = 'https://github.com/Ethanol-png/Huter-Home/issues/new';

/**
 * A pre-filled public report about a site that was blocked by mistake. It names the site only,
 * never the full address, because addresses can hold private details. Nothing is sent until the
 * person presses GitHub's own button.
 */
export function falseAlarmReport(host: string, why: WarningKind, listsDate: string, version: string): string {
  const url = new URL(NEW_ISSUE);
  url.searchParams.set('title', `False alarm: ${host}`);
  url.searchParams.set(
    'body',
    [
      `**Site:** ${host}`,
      `**Hüter Guard said:** ${why}`,
      `**Lists from:** ${listsDate}`,
      `**Version:** ${version}`,
      '',
      '**What the site is for (optional):**',
      '',
      '_This report is public. Please leave out anything private._',
    ].join('\n'),
  );
  return url.href;
}
