// Made-up results for looking at the screens in a browser. The app never loads
// this file, and the title bar says "Sample data" whenever it is used.
import type { Area } from './bindings/Area';
import type { Dashboard } from './bindings/Dashboard';
import type { FindingView } from './bindings/FindingView';
import type { Module } from './bindings/Module';
import type { Status } from './bindings/Status';

function finding(
  id: string,
  module: Module,
  area: Area,
  status: Status,
  label: string,
  short: string,
  willDo: string | null = null,
): FindingView {
  return {
    schema: 1,
    id,
    module,
    area,
    status,
    text: { id, params: {} },
    evidence: [{ label: 'Source', value: 'Sample data', private: false }],
    fix: null,
    found_at: '2026-12-22T07:30:00Z',
    words: {
      title: `${label}: ${short}`,
      label,
      short,
      means: 'This is made-up text that shows where the explanation goes.',
      will_do: willDo,
      button: null,
    },
  };
}

const good: FindingView[] = [
  finding('antivirus', 'protect', 'protection', 'good', 'Real-time antivirus', 'Microsoft Defender, on'),
  finding('web', 'protect', 'protection', 'good', 'Web and scam filter', 'On for every device'),
  finding('scan', 'scan', 'protection', 'good', 'Last scan', 'Today 7:30 am, 0 threats'),
  finding('backup', 'drive', 'backups', 'good', 'Backup', 'Yesterday, encrypted'),
  finding('clean.free-space', 'clean', 'device', 'good', 'Free space', 'C: has 212 GB free'),
  finding('clean.drive-health', 'clean', 'device', 'good', 'Drive health', 'Good'),
  finding('clean.battery', 'clean', 'device', 'good', 'Battery', 'Holds 87% of what it did when new'),
  finding('clean.devices', 'clean', 'device', 'good', 'Devices', 'All working'),
  finding('clean.speed', 'clean', 'device', 'good', 'PC speed', 'As fast as before'),
];

const fix = (id: string, params: FindingView['fix'] extends infer F ? (F extends { params: infer P } ? P : never) : never): FindingView['fix'] => ({
  id,
  params,
  group: 'settings',
  risk: 'low',
  undo: 'full',
  needs: { admin: true, restart: false, apps_closed: false },
  bytes: null,
});

const small: FindingView[] = [
  {
    ...finding('ransomware', 'protect', 'protection', 'attention', 'Ransomware shield', 'Folder protection off', 'Turn folder protection on. You can undo this.'),
    fix: fix('defender.turn-on', { protection: 'ransomware-shield' }),
  },
  finding('apps', 'protect', 'updates', 'attention', 'App updates', '4 apps out of date', 'Update the 4 apps.'),
];

const startup = finding('clean.startup', 'clean', 'device', 'info', 'Startup items', 'Teams: 8 s slower');
const urgent = finding('defender-off', 'protect', 'protection', 'urgent', 'Real-time antivirus', 'Off', 'Turn Microsoft Defender back on.');
const unknown = finding('firewall', 'network', 'network', 'unknown', 'Firewall', "Couldn't be read");

function dashboard(
  score: number | null,
  verdict: Dashboard['overview']['verdict'],
  findings: FindingView[],
): Dashboard {
  const counts = { good: 0, info: 0, unknown: 0, attention: 0, urgent: 0 };
  for (const f of findings) counts[f.status] += 1;
  const top = findings
    .filter((f) => f.status === 'urgent' || f.status === 'attention')
    .sort((a, b) => Number(b.status === 'urgent') - Number(a.status === 'urgent'))
    .slice(0, 3)
    .map((f) => f.id);
  // The same arithmetic as `hu_core::Overview`.
  const areas = (['protection', 'updates', 'device', 'network', 'privacy', 'backups'] as const).map((area) => {
    const own = { good: 0, info: 0, unknown: 0, attention: 0, urgent: 0 };
    for (const f of findings) if (f.area === area) own[f.status] += 1;
    const scored = own.good + own.attention + own.urgent;
    return { area, counts: own, score: scored === 0 ? null : Math.max(0, 100 - 16 * own.attention - 50 * own.urgent) };
  });
  return { overview: { score, verdict, counts, areas, top }, findings };
}

export function sampleDashboard(name: string): Dashboard {
  switch (name) {
    case 'empty':
      return dashboard(null, 'not-checked', []);
    case 'partial':
      return dashboard(100, 'partial', [...good, unknown]);
    case 'urgent':
      return dashboard(49, 'needs-you', [urgent, ...good.slice(1), ...small]);
    default:
      return dashboard(92, 'protected', [...good.slice(0, 3), ...small, ...good.slice(3), startup]);
  }
}

/** A few made-up days, ending at the sample's own score. */
export function sampleScores(name: string) {
  const score = sampleDashboard(name).overview.score;
  if (name === 'empty' || score === null) return [];
  return [74, 74, 81, 88, score].map((s, i) => ({ at: `2026-12-${18 + i * 2}T12:00:00Z`, score: s }));
}
