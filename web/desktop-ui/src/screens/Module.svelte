<script lang="ts">
  import { FindingCard, Pill, StatusIcon } from '@huter/design-system';

  import { dashboard } from '../lib/dashboard.svelte';
  import type { ModuleEntry } from '../lib/modules';
  import ScreenHeader from '../shell/ScreenHeader.svelte';

  interface Props {
    module: ModuleEntry;
  }

  let { module }: Props = $props();

  const findings = $derived(dashboard.findings.filter((f) => f.module === module.id));
  // Fixed for the life of this component: App makes a new one for each module.
  // svelte-ignore state_referenced_locally
  const screen = module.screen?.();
</script>

<ScreenHeader title={module.title} intro={module.intro} />

{#if screen}
  {#await screen then { default: Screen }}
    <Screen />
  {:catch}
    <p role="alert">This screen couldn't be opened. Close Hüter and start it again.</p>
  {/await}
{:else}
  <div class="page">
    {#each findings as finding (finding.id)}
      <FindingCard
        status={finding.status}
        title={finding.words.title}
        means={finding.words.means}
        willDo={finding.words.will_do}
        evidence={finding.evidence}
      />
    {/each}
    <section>
      <h2>What belongs here</h2>
      <ul>
        {#each module.features as feature (feature.label)}
          <li>
            <StatusIcon status={feature.ready ? 'good' : 'off'} size={18} />
            {feature.label}
            {#if !feature.ready}<Pill>Soon</Pill>{/if}
          </li>
        {/each}
      </ul>
    </section>
  </div>
{/if}

<style>
  .page {
    display: grid;
    gap: var(--hu-space-4);
    max-width: 760px;
  }

  section {
    padding: var(--hu-space-5);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  h2 {
    font: 700 1.125rem / 1.35 var(--hu-font-display);
  }

  ul {
    display: grid;
    gap: 10px;
    margin-top: var(--hu-space-3);
  }

  li {
    display: flex;
    align-items: center;
    gap: 10px;
  }
</style>
