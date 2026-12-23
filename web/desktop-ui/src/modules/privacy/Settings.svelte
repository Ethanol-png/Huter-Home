<!-- The privacy results of the checkup. Hüter only reads them. -->
<script lang="ts">
  import { Button } from '@huter/design-system';

  import { inApp } from '../../lib/backend';
  import type { FindingView } from '../../lib/bindings/FindingView';
  import { dashboard } from '../../lib/dashboard.svelte';
  import FindingItem from '../../lib/FindingItem.svelte';
  import { count, needsAction } from '../../lib/findings';
  import Row from '../protect/Row.svelte';

  let sample = $state.raw<FindingView[]>([]);
  if (!inApp) void import('./sample').then((s) => (sample = s.sampleFindings));

  const own = $derived([...dashboard.findings.filter((f) => f.module === 'privacy'), ...sample]);
  const worth = $derived(own.filter(needsAction));
  const rest = $derived(
    [
      { title: "Couldn't be checked", findings: own.filter((f) => f.status === 'unknown') },
      { title: 'Good to know', findings: own.filter((f) => f.status === 'info') },
      { title: 'In order', findings: own.filter((f) => f.status === 'good') },
    ].filter((group) => group.findings.length > 0),
  );
</script>

<div class="page">
  <div>
    <Button icon="updates" onclick={dashboard.refresh} disabled={dashboard.busy}>
      {dashboard.busy ? 'Checking' : 'Check again'}
    </Button>
  </div>
  {#if dashboard.error}<p role="alert">The check didn't finish: {dashboard.error}</p>{/if}

  {#if worth.length > 0}
    <section aria-label="Worth changing">
      <h2>{count(worth.length, 'setting', 'settings')} worth a look</h2>
      <div class="cards">
        {#each worth as finding (finding.id)}<FindingItem {finding} />{/each}
      </div>
    </section>
  {/if}
  {#each rest as { title, findings } (title)}
    <section aria-label={title}>
      <h2>{title}</h2>
      <ul class="rows">
        {#each findings as finding (finding.id)}<Row {finding} />{/each}
      </ul>
    </section>
  {/each}
</div>

<style>
  .page {
    display: grid;
    gap: var(--hu-space-5);
  }

  h2 {
    margin-bottom: var(--hu-space-3);
    font: 700 1.125rem / 1.35 var(--hu-font-display);
  }

  .cards {
    display: grid;
    gap: var(--hu-space-4);
  }

  .rows {
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }
</style>
