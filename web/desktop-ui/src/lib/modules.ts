import type { Component } from 'svelte';

import type { Module as ModuleId } from './bindings/Module';

export type { ModuleId };

export interface Feature {
  label: string;
  /** False until the feature works in the app. It is then marked "Soon". */
  ready: boolean;
  /** Said instead of "Soon" about a feature that isn't ready. */
  pill?: string;
}

export interface ModuleInfo {
  title: string;
  icon: string;
  /** One sentence at the top of the module's screen. */
  intro: string;
  features: readonly Feature[];
}

export interface ModuleEntry extends ModuleInfo {
  id: ModuleId;
  /** Loads the module's screen, once it has one. */
  screen: (() => Promise<{ default: Component }>) | undefined;
}

/** The order in the side bar. */
const ORDER: readonly ModuleId[] = [
  'scan',
  'protect',
  'clean',
  'passwords',
  'privacy',
  'network',
  'router',
  'family',
  'drive',
];

// A module is a folder in src/modules with a module.ts, and a Screen.svelte once
// it has a screen. There is no list to add it to.
const infos = import.meta.glob<ModuleInfo>('../modules/*/module.ts', {
  import: 'default',
  eager: true,
});
const screens = import.meta.glob<{ default: Component }>('../modules/*/Screen.svelte');

export const modules: readonly ModuleEntry[] = ORDER.map((id) => {
  const info = infos[`../modules/${id}/module.ts`];
  if (!info) throw new Error(`src/modules/${id}/module.ts is missing`);
  return { ...info, id, screen: screens[`../modules/${id}/Screen.svelte`] };
});
