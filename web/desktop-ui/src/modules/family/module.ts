import type { ModuleInfo } from '../../lib/modules';

export default {
  title: 'Family',
  icon: 'family',
  intro: 'Bedtimes, pauses and safer browsing for the devices you choose.',
  features: [
    { label: 'Kinds of sites blocked per person', ready: true },
    { label: 'Pause any device', ready: true },
    { label: 'Bedtime schedules', ready: true },
    { label: 'Guest Wi-Fi', ready: true },
    { label: 'Kid-safe filtering', ready: true },
  ],
} satisfies ModuleInfo;
