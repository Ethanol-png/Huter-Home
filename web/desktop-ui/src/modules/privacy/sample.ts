/** A made-up PC for looking at the screens in a plain browser. */
import accounts from '../../../../../docs/copy/en/guides/accounts.toml';
import adBlocker from '../../../../../docs/copy/en/guides/ad-blocker.toml';
import breach from '../../../../../docs/copy/en/guides/breach.toml';
import brokers from '../../../../../docs/copy/en/guides/data-brokers-au.toml';
import hacked from '../../../../../docs/copy/en/guides/hacked.toml';
import passwordManager from '../../../../../docs/copy/en/guides/password-manager.toml';
import phoneDns from '../../../../../docs/copy/en/guides/phone-dns.toml';
import twoFactor from '../../../../../docs/copy/en/guides/two-factor.toml';
import type { FindingView } from '../../lib/bindings/FindingView';
import type { Status } from '../../lib/bindings/Status';
import type { Guide, Permission, PrivacyApi, Step } from './api';

interface Written {
  title: string;
  intro: string;
  checked: string;
  section: { id: string; title: string; step: Omit<Step, 'done'>[] }[];
}

function guide(id: string, written: Written, ticked: Set<string>): Guide {
  const { section, ...rest } = written;
  return {
    id,
    ...rest,
    sections: section.map(({ step, ...part }) => ({
      ...part,
      steps: step.map((s) => ({ ...s, done: ticked.has(`${id}/${s.id}`) })),
    })),
  };
}

const PERMISSIONS: Permission[] = [
  {
    id: 'camera',
    switch: 'on',
    apps: [
      { name: 'meetings.exe', id: 'C:\\Program Files\\Meetings\\meetings.exe', desktop: true, allowed: 'yes', last_used: '2026-12-21T09:00:00Z' },
      { name: 'Microsoft.WindowsCamera', id: 'Microsoft.WindowsCamera_8wekyb', desktop: false, allowed: 'yes', last_used: null },
      { name: 'Photo Booth', id: 'PhotoBooth_123', desktop: false, allowed: 'no', last_used: null },
    ],
  },
  { id: 'microphone', switch: 'on', apps: [] },
  { id: 'location', switch: 'off', apps: [] },
  { id: 'screen-capture', switch: 'not-set', apps: [] },
  { id: 'contacts', switch: 'unknown', apps: [] },
];

function finding(id: string, status: Status, label: string, short: string): FindingView {
  return {
    schema: 1,
    id,
    module: 'privacy',
    area: 'privacy',
    status,
    text: { id, params: {} },
    evidence: [],
    fix: null,
    found_at: '2026-12-22T07:30:00Z',
    words: {
      title: `${label}: ${short}`,
      label,
      short,
      means: 'This is made-up text that shows where the explanation goes.',
      will_do: null,
      button: status === 'good' ? null : 'Open settings',
    },
  };
}

export const sampleFindings: FindingView[] = [
  finding('checkup.advertising-id', 'attention', 'Advertising ID', 'On'),
  finding('checkup.activity-history', 'info', 'Activity history', 'Look in Settings'),
  finding('checkup.clipboard-sync', 'good', 'Clipboard sync', 'Off'),
];

export function samplePrivacy(): PrivacyApi {
  const ticked = new Set<string>();
  let number = 0;
  return {
    permissions: async () => PERMISSIONS,
    pick: async () => ({
      number: ++number,
      files: [
        { path: 'C:\\Users\\Sam\\Pictures\\beach.jpg', found: ['location', 'camera', 'taken', 'preview'] },
        { path: 'C:\\Users\\Sam\\Pictures\\chart.png', found: [] },
      ],
      refused: [['C:\\Users\\Sam\\Pictures\\garden.heic', "Hüter can't clean HEIC or AVIF pictures yet"]],
    }),
    clean: async (_number, _elsewhere, report) => {
      report({ done: 1, total: 2 });
      return {
        saved: [
          'C:\\Users\\Sam\\Pictures\\beach (details removed).jpg',
          'C:\\Users\\Sam\\Pictures\\chart (details removed).png',
        ],
        failed: [],
        stopped: false,
      };
    },
    stop: async () => {},
    learn: async () => [
      { id: 'score', title: 'What the score means', means: 'A check that couldn’t be completed never counts as good.' },
      { id: 'backups', title: 'Backups', means: 'A backup is a second copy of your files, kept apart from the PC.' },
    ],
    guides: async () => [
      guide('data-brokers-au', brokers as Written, ticked),
      guide('breach', breach as Written, ticked),
      guide('hacked', hacked as Written, ticked),
      guide('accounts', accounts as Written, ticked),
      guide('password-manager', passwordManager as Written, ticked),
      guide('two-factor', twoFactor as Written, ticked),
      guide('ad-blocker', adBlocker as Written, ticked),
      guide('phone-dns', phoneDns as Written, ticked),
    ],
    tick: async (id, step, done) => void (done ? ticked.add(`${id}/${step}`) : ticked.delete(`${id}/${step}`)),
    clear: async (id) => {
      for (const key of ticked) if (key.startsWith(`${id}/`)) ticked.delete(key);
    },
    open: async () => {},
  };
}
