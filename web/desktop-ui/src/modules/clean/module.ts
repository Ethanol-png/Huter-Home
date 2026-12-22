import type { ModuleInfo } from '../../lib/modules';

export default {
  title: 'Clean & speed up',
  icon: 'clean',
  intro: 'Frees space and finds what slows this PC down. You see everything before it goes.',
  features: [
    { label: 'Deep Clean: one scan, one review, undo all', ready: true },
    { label: 'Junk and browser cleanup', ready: true },
    { label: 'Big files and duplicates', ready: true },
    { label: 'Removing apps and what they leave behind', ready: true },
    { label: 'Drive health, battery and drivers', ready: true },
    { label: 'Startup items and speed test', ready: true },
    { label: 'App updates in one click', ready: false },
  ],
} satisfies ModuleInfo;
