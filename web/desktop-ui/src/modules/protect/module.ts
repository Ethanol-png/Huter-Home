import type { ModuleInfo } from '../../lib/modules';

export default {
  title: 'Protect',
  icon: 'protect',
  intro: 'Checks the settings that keep this PC safe, and changes them when you click.',
  features: [
    { label: 'Security checkup', ready: true },
    { label: 'Ransomware shield', ready: true },
    { label: 'Scam and phishing extension', ready: false, pill: 'Not in stores yet' },
    { label: 'Exploit hardening', ready: true },
    { label: 'Trusted root certificates', ready: true },
  ],
} satisfies ModuleInfo;
