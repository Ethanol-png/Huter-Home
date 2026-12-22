import type { ModuleInfo } from '../../lib/modules';

export default {
  title: 'Router',
  icon: 'router',
  intro: 'Makes your router safer, with OpenWrt and a small Hüter layer on top.',
  features: [
    { label: 'Weak spot check and fixes with a way back', ready: true },
    { label: 'Filtering for every device', ready: true },
    { label: 'Guest network and smart-device zone', ready: true },
    { label: 'Pause and bedtime for devices', ready: true },
    { label: 'Checked firmware updates', ready: true },
    { label: 'Home VPN with QR code', ready: false },
    { label: 'Bad address blocking', ready: false },
  ],
} satisfies ModuleInfo;
