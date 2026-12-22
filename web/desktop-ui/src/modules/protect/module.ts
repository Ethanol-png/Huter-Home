import type { ModuleInfo } from '../../lib/modules';

export default {
  title: 'Protect',
  icon: 'protect',
  intro: 'Checks the settings that keep this PC safe, and shows you where to change them.',
  features: [
    { label: 'Security checkup', ready: true },
    { label: 'Ransomware shield', ready: false },
    { label: 'Scam and phishing filter', ready: false },
    { label: 'Exploit hardening', ready: false },
  ],
} satisfies ModuleInfo;
