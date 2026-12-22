import type { ModuleInfo } from '../../lib/modules';

export default {
  title: 'Privacy',
  icon: 'privacy',
  intro: 'Shows what can see, hear and follow you on this PC.',
  features: [
    { label: 'Privacy settings check', ready: true },
    { label: 'Camera and microphone log', ready: false },
    { label: 'App permissions', ready: true },
    { label: 'Photo cleaner', ready: true },
    { label: 'Opt-out and leak guides', ready: true },
  ],
} satisfies ModuleInfo;
