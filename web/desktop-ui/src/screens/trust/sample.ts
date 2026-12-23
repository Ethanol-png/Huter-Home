// A made-up PC, for the screens in a plain browser.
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

export const sampleTrust: TrustApi = {
  report: async () => REPORT,
  saveReport: async () => {
    throw 'A plain browser can’t save this. The app can.';
  },
};
