import type { ModuleInfo } from '../../lib/modules';

export default {
  title: 'Network',
  icon: 'network',
  intro: 'Shows every device on your network and what is open to the internet.',
  features: [
    { label: 'Device list and alerts', ready: false },
    { label: 'Open doors check', ready: false },
    { label: 'Activity timeline', ready: false },
    { label: 'Travel mode', ready: false },
  ],
} satisfies ModuleInfo;
