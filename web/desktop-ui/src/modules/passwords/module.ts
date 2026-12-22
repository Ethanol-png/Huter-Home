import type { ModuleInfo } from '../../lib/modules';

export default {
  title: 'Passwords & accounts',
  icon: 'password',
  intro: 'Finds passwords that have leaked, without sending them anywhere.',
  features: [
    { label: 'Breach check', ready: true },
    { label: 'Strength meter', ready: true },
    { label: 'Secret file finder', ready: false },
    { label: 'Two-factor guide', ready: true },
  ],
} satisfies ModuleInfo;
