import type { ModuleInfo } from '../../lib/modules';

export default {
  title: 'Protect',
  icon: 'protect',
  intro: 'Checks the settings that keep this PC safe, and changes them when you click.',
  features: [
    { label: 'Security checkup', ready: true },
    { label: 'Ransomware shield', ready: true },
    { label: 'Scam and phishing filter', ready: false },
    { label: 'Exploit hardening', ready: false },
  ],
} satisfies ModuleInfo;
