import type { ModuleInfo } from '../../lib/modules';

export default {
  title: 'Privacy',
  icon: 'privacy',
  intro: 'Shows what can see, hear and follow you on this PC.',
  features: [
    { label: 'Privacy settings check', ready: false },
    { label: 'Camera and microphone log', ready: false },
    { label: 'App permissions', ready: false },
    { label: 'Photo cleaner', ready: false },
  ],
} satisfies ModuleInfo;
