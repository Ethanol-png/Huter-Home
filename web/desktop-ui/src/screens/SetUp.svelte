<script lang="ts">
  import { Button } from '@huter/design-system';

  import type { FindingView } from '../lib/bindings/FindingView';
  import { dashboard } from '../lib/dashboard.svelte';
  import { fixes, trouble } from '../lib/fixes/api';
  import { needsAction, preselected } from '../lib/findings';
  import { reveal } from '../lib/reveal';

  /** Fixes that are safe to tick for the person. */
  const ready = $derived(dashboard.findings.filter((f) => needsAction(f) && preselected(f)));

  let open = $state(false);
  let busy = $state(false);
  let skipped = $state<Record<string, boolean>>({});
  let results = $state.raw<{ title: string; ok: boolean; reason: string }[]>([]);

  async function apply() {
    const chosen: FindingView[] = ready.filter((f) => !skipped[f.id]);
    busy = true;
    results = [];
    const api = await fixes();
    for (const finding of chosen) {
      const fix = finding.fix;
      if (!fix) continue;
      const title = finding.words.label ?? finding.words.title;
      try {
        await api.make(fix.id, fix.params, finding.id);
        results = [...results, { title, ok: true, reason: '' }];
      } catch (reason) {
        results = [...results, { title, ok: false, reason: trouble(reason).title }];
      }
    }
    busy = false;
    open = false;
    void dashboard.refresh();
  }
</script>

{#if ready.length > 0 || results.length > 0}
  <section aria-labelledby="setup-title">
    <h2 id="setup-title">Set it up for me</h2>
    {#if results.length > 0}
      <!-- Above the button that made them, which a long list can push out of sight. -->
      <ul role="status" {@attach reveal}>
        {#each results as result (result.title)}
          <li>{result.title}: {result.ok ? 'done' : `not done. ${result.reason}`}</li>
        {/each}
      </ul>
    {/if}
    {#if ready.length > 0 && !open}
      <p>Switches on the safe defaults. You see the list first, and each change can be undone where Windows allows.</p>
      <div><Button kind="primary" onclick={() => (open = true)}>Show the changes</Button></div>
    {:else if ready.length > 0}
      <ul>
        {#each ready as finding (finding.id)}
          <li>
            <label>
              <input type="checkbox" checked={!skipped[finding.id]} onchange={(e) => (skipped[finding.id] = !e.currentTarget.checked)} />
              <span><strong>{finding.words.label ?? finding.words.title}</strong> {finding.words.will_do ?? ''}</span>
            </label>
          </li>
        {/each}
      </ul>
      <div class="actions">
        <Button kind="primary" onclick={apply} disabled={busy}>{busy ? 'Working' : 'Apply these'}</Button>
        <Button onclick={() => (open = false)} disabled={busy}>Not now</Button>
      </div>
    {/if}
  </section>
{/if}

<style>
  section {
    display: grid;
    gap: var(--hu-space-3);
    max-width: 760px;
    margin-bottom: var(--hu-space-4);
    padding: var(--hu-space-5);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-panel);
  }

  h2 {
    font: 700 1.125rem / 1.35 var(--hu-font-display);
  }

  ul {
    display: grid;
    gap: var(--hu-space-2);
  }

  label {
    display: flex;
    align-items: baseline;
    gap: var(--hu-space-3);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-3);
  }
</style>
