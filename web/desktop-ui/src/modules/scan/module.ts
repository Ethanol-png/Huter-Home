import type { ModuleInfo } from '../../lib/modules';

export default {
  title: 'Scan & remove',
  icon: 'search',
  intro: 'A second opinion next to Microsoft Defender, which stays on.',
  features: [
    { label: 'Malware and adware scan', ready: true },
    { label: 'Three detection engines', ready: true },
    { label: 'Encrypted quarantine', ready: true },
    { label: 'Download and startup watch', ready: true },
    { label: 'Activity timeline', ready: true },
    { label: 'Switched-off protection alerts', ready: true },
    { label: 'Quiet during games and presentations', ready: true },
    { label: 'Open a file in Windows Sandbox', ready: true },
    { label: 'Secret file finder', ready: true },
    { label: 'Where personal files are: cloud folders and drive encryption', ready: true },
  ],
} satisfies ModuleInfo;
