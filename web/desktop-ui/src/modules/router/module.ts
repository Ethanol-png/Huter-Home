import type { ModuleInfo } from '../../lib/modules';

export default {
  title: 'Router',
  icon: 'router',
  intro: 'Makes your router safer, or builds secure firmware for one that supports it.',
  features: [
    { label: 'Filtering for every device', ready: false },
    { label: 'Bad address blocking', ready: false },
    { label: 'Smart-device zone', ready: false },
    { label: 'Home VPN with QR code', ready: false },
  ],
} satisfies ModuleInfo;
