// A made-up PC, for the screens in a plain browser.
import type { HealthReport } from '../../lib/bindings/trust/HealthReport';
import type { OwnData } from '../../lib/bindings/trust/OwnData';
import type { TrustApi } from './api';

const REPORT = `Hüter Home support report

Hüter version: 0.1.0
Windows version: 25H2, build 26200.7462
Architecture: x86_64
Threat data version: 1
Service reachable: yes
Watching: on

Findings
checkup.firewall: good
checkup.defender: good
drive.backup: attention
updates.apps: unknown
`;

const HEALTH: HealthReport = {
  title: 'Hüter Home health report',
  date: '24 December 2026 (UTC)',
  warning:
    'Read it through before you share it. Hüter leaves out what the checks saw, and the names and numbers inside sentences, but names of devices and apps may still appear.',
  sections: [
    {
      heading: 'Summary',
      notes: [],
      lines: [
        { name: 'Score', detail: '84 out of 100' },
        { name: 'Verdict', detail: 'Some checks are missing.' },
        { name: "Checks that couldn't be completed", detail: '1' },
      ],
    },
    {
      heading: 'Areas',
      notes: ['"Not checked" is not the same as good.'],
      lines: [
        { name: 'Protection', detail: "100 out of 100 (1 couldn't be completed)" },
        { name: 'Backups', detail: 'not checked' },
      ],
    },
    { heading: 'Not checked', notes: ["Hüter couldn't tell. This doesn't mean these are fine."], lines: [{ name: "Hüter couldn't check for app updates", detail: '' }] },
    {
      heading: 'Last scan and backup',
      notes: [],
      lines: [
        { name: 'Last scan', detail: '20 December 2026' },
        { name: 'Last backup', detail: 'none recorded by Hüter' },
      ],
    },
    {
      heading: 'The last 30 days',
      notes: ['Hüter notes events only while it is open and keeps only the newest 1,000, so this may not cover the whole time.'],
      lines: [
        { name: 'Changes in the undo history', detail: '3' },
        { name: 'Events in the timeline', detail: '12' },
      ],
    },
  ],
};

let kept: OwnData[] = [
  { id: 'timeline', files: 2, bytes: 18_400 },
  { id: 'network', files: 4, bytes: 9_200 },
  { id: 'pc-history', files: 2, bytes: 3_100 },
  { id: 'guides', files: 1, bytes: 120 },
  { id: 'deep-clean', files: 3, bytes: 5_600 },
  { id: 'scan', files: null, bytes: null },
  { id: 'backups', files: 1, bytes: 340 },
];

export const sampleTrust: TrustApi = {
  report: async () => REPORT,
  saveReport: async () => {
    throw 'A plain browser can’t save this. The app can.';
  },
  health: async () => HEALTH,
  saveHealth: async () => {
    throw 'A plain browser can’t save this. The app can.';
  },
  data: async () => kept,
  exportData: async () => {
    throw 'A plain browser can’t save a copy. The app can.';
  },
  forgetData: async (chosen) => {
    kept = kept.map((item) => (chosen.includes(item.id) ? { ...item, files: 0, bytes: 0 } : item));
    return chosen.map((id) => ({ id, error: null }));
  },
};
