<script lang="ts">
  import { StatusIcon } from '@huter/design-system';

  import type { Battery } from '../../lib/bindings/pc/Battery';
  import { dashboard } from '../../lib/dashboard.svelte';
  import { number } from '../../lib/pc/words';
  import Facts from './Facts.svelte';

  let { battery }: { battery: Battery } = $props();

  /** The same words as on the overview. */
  const finding = $derived(dashboard.findings.find((f) => f.id === 'clean.battery'));
  const hours = (mwh: number | null) => (mwh === null ? null : `${number(mwh / 1000, 1)} Wh`);
</script>

<article>
  {#if finding}
    <h3><StatusIcon status={finding.status} size={22} />{finding.words.title}</h3>
    <p>{finding.words.means}</p>
  {/if}
  <Facts
    facts={[
      ['Holds, compared with new', battery.health === null ? null : `${battery.health}%`],
      ['Holds now when full', hours(battery.full_mwh)],
      ['Held when new', hours(battery.design_mwh)],
      ['Charge', battery.charge === null ? null : `${battery.charge}%${battery.charging ? ', charging' : ''}`],
    ]}
  />
</article>

<style>
  article {
    display: grid;
    gap: var(--hu-space-3);
    padding: var(--hu-space-5);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  h3 {
    display: flex;
    align-items: center;
    gap: var(--hu-space-2);
    font: 700 1rem / 1.4 var(--hu-font-display);
  }

  p {
    max-width: 68ch;
    color: var(--hu-text-2);
  }
</style>
