import type { ModuleInfo } from '../../lib/modules';

export default {
  title: 'Family',
  icon: 'family',
  intro: 'Bedtimes, pauses and safer browsing for the devices you choose.',
  features: [
    { label: 'Pause any device', ready: false },
    { label: 'Bedtime schedules', ready: false },
    { label: 'Guest Wi-Fi', ready: false },
    { label: 'Kid-safe filtering', ready: false },
  ],
} satisfies ModuleInfo;
