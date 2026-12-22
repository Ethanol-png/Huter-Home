import type { ModuleInfo } from '../../lib/modules';

export default {
  title: 'Scan & remove',
  icon: 'search',
  intro: 'A second opinion next to Microsoft Defender, which stays on.',
  features: [
    { label: 'Malware and adware scan', ready: false },
    { label: 'Three detection engines', ready: false },
    { label: 'Encrypted quarantine', ready: false },
    { label: 'Download and startup watch', ready: false },
  ],
} satisfies ModuleInfo;
