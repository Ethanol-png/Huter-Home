<script lang="ts">
  import { Button, StatusIcon } from '@huter/design-system';

  import type { FindingView } from '../../lib/bindings/FindingView';
  import { dashboard } from '../../lib/dashboard.svelte';
  import FindingItem from '../../lib/FindingItem.svelte';
  import { count, needsAction } from '../../lib/findings';
  import Certificates from './Certificates.svelte';
  import Defender from './Defender.svelte';
  import Dns from './Dns.svelte';
  import Extensions from './Extensions.svelte';
  import Guard from './Guard.svelte';
  import Row from './Row.svelte';

  const own = $derived(dashboard.findings.filter((f) => f.module === 'protect'));
  const fixes = $derived(
    own.filter(needsAction).toSorted((a, b) => Number(b.status === 'urgent') - Number(a.status === 'urgent')),
  );
  const rest = $derived<{ title: string; findings: FindingView[] }[]>(
    [
      { title: "Couldn't be checked", findings: own.filter((f) => f.status === 'unknown') },
      { title: 'Good to know', findings: own.filter((f) => f.status === 'info') },
      { title: 'In order', findings: own.filter((f) => f.status === 'good') },
    ].filter((group) => group.findings.length > 0),
  );

  const tally = $derived([
    { status: 'attention', number: fixes.length, label: 'to look at' },
    { status: 'good', number: own.filter((f) => f.status === 'good').length, label: 'in order' },
    { status: 'info', number: own.filter((f) => f.status === 'info').length, label: 'good to know' },
    { status: 'unknown', number: own.filter((f) => f.status === 'unknown').length, label: "couldn't check" },
  ] as const);
</script>

<div class="page">
  <section class="summary" aria-label="Security checkup" aria-busy={dashboard.busy}>
    <ul>
      {#each tally as { status, number, label } (label)}
        <li>
          <strong>{dashboard.data ? number : '–'}</strong>
          <span><StatusIcon {status} size={16} />{label}</span>
        </li>
      {/each}
    </ul>
    <Button icon="updates" onclick={dashboard.refresh} disabled={dashboard.busy}>
      {dashboard.busy ? 'Checking' : 'Check again'}
    </Button>
  </section>

  {#if dashboard.error}<p role="alert">The check didn't finish: {dashboard.error}</p>{/if}

  {#if fixes.length > 0}
    <section aria-label="Worth changing">
      <h2>{count(fixes.length, 'setting', 'settings')} worth a look</h2>
      <div class="cards">
        {#each fixes as finding (finding.id)}<FindingItem {finding} />{/each}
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
  <Defender />
  <Dns />
  <Extensions />
  <Certificates />
  <Guard />
  <p class="note">Nothing changes without your click. Changes are listed in the undo history.</p>
</div>

<style>
  .page {
    display: grid;
    /* A section with long words wraps them instead of widening the page. */
    grid-template-columns: minmax(0, 1fr);
    gap: var(--hu-space-5);
    max-width: 960px;
  }

  .summary {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--hu-space-4) var(--hu-space-6);
    padding: var(--hu-space-5);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-panel);
  }

  .summary ul {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-4) var(--hu-space-7);
  }

  .summary strong {
    display: block;
    font: 900 2rem / 1 var(--hu-font-display);
  }

  .summary span {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 8px;
    color: var(--hu-text-2);
    font-size: var(--hu-size-14);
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

  .note {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }
</style>
