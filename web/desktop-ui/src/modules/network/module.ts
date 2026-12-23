import type { ModuleInfo } from '../../lib/modules';

export default {
  title: 'Network',
  icon: 'network',
  intro: 'Shows every device on your network, what is open, and how fast it is.',
  features: [
    { label: 'Device list and alerts', ready: true },
    { label: 'Open doors check', ready: true },
    { label: 'Internet speed test', ready: true },
    { label: 'App firewall', ready: true },
    { label: 'Wi-Fi and DNS checks', ready: true },
    { label: 'Activity timeline', ready: false },
    { label: 'Travel mode', ready: true },
  ],
} satisfies ModuleInfo;
