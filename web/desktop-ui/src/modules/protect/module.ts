import type { ModuleInfo } from '../../lib/modules';

export default {
  title: 'Protect',
  icon: 'protect',
  intro: 'Checks the settings that keep this PC safe, and offers a fix you can undo.',
  features: [
    { label: 'Security checkup', ready: false },
    { label: 'Ransomware shield', ready: false },
    { label: 'Scam and phishing filter', ready: false },
    { label: 'Exploit hardening', ready: false },
  ],
} satisfies ModuleInfo;
