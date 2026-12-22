import type { ModuleInfo } from '../../lib/modules';

export default {
  title: 'Passwords & accounts',
  icon: 'password',
  intro: 'Finds passwords that have leaked, without sending them anywhere.',
  features: [
    { label: 'Breach check', ready: false },
    { label: 'Strength meter', ready: false },
    { label: 'Secret file finder', ready: false },
    { label: 'Two-factor guide', ready: false },
  ],
} satisfies ModuleInfo;
