// A made-up PC, for the screens in a plain browser.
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
  data: async () => kept,
  exportData: async () => {
    throw 'A plain browser can’t save a copy. The app can.';
  },
  forgetData: async (chosen) => {
    kept = kept.map((item) => (chosen.includes(item.id) ? { ...item, files: 0, bytes: 0 } : item));
    return chosen.map((id) => ({ id, error: null }));
  },
};
