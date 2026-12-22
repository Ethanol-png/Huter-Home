import type { ModuleInfo } from '../../lib/modules';

export default {
  title: 'Drive & backups',
  icon: 'drive',
  intro: 'Turns a USB stick into an encrypted drive, and keeps safe copies of your files.',
  features: [
    { label: 'Encrypted USB drive', ready: false },
    { label: 'Encrypted backups', ready: false },
    { label: 'Security key unlock', ready: false },
    { label: 'File shredder', ready: false },
  ],
} satisfies ModuleInfo;
