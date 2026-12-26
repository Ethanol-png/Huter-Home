import type { ModuleInfo } from '../../lib/modules';

export default {
  title: 'Drive & backups',
  icon: 'drive',
  intro: 'Turns a USB stick into an encrypted drive, and keeps safe copies of your files.',
  features: [
    { label: 'Encrypted USB drive', ready: true },
    { label: 'Encrypted backups', ready: true },
    { label: 'Folder lock', ready: true },
    { label: 'Security key unlock', ready: false },
    { label: 'File shredder', ready: true },
  ],
} satisfies ModuleInfo;
