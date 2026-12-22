<script lang="ts">
  import { Button, Select } from '@huter/design-system';
  import { onMount } from 'svelte';

  import type { DnsView } from '../../lib/bindings/fixes/DnsView';
  import type { Trouble } from '../../lib/bindings/fixes/Trouble';
  import type { Provider } from '../../lib/bindings/dns/Provider';
  import { fixes, trouble } from '../../lib/fixes/api';

  let view = $state.raw<DnsView | null>(null);
  let problem = $state.raw<Trouble | null>(null);
  let chosen = $state<Provider | null>(null);
  let message = $state<string | null>(null);
  let busy = $state(false);

  const options = $derived(
    (view?.providers ?? []).map((p) => ({ value: p.provider, label: p.words.title, detail: p.words.means })),
  );

  async function load() {
    try {
      view = await (await fixes()).dns();
      chosen = view.current;
    } catch (reason) {
      problem = trouble(reason);
    }
  }

  async function use() {
    if (!chosen) return;
    busy = true;
    problem = null;
    message = null;
    try {
      await (await fixes()).make('dns.use-provider', { provider: chosen }, '');
      message = 'Done. It is in the undo history.';
    } catch (reason) {
      problem = trouble(reason);
    } finally {
      await load();
      busy = false;
    }
  }

  onMount(load);
</script>

<section aria-labelledby="dns-title">
  <h2 id="dns-title">Safe DNS</h2>
  <p class="note">
    Blocks dangerous sites for every app at once. The provider you choose sees which sites this PC looks up, instead of your
    internet provider.
  </p>
  {#if problem}<p role="alert">{problem.title}. {problem.means}</p>{/if}
  {#if view}
    <Select label="Look up site addresses with" {options} bind:value={chosen} />
    {#if view.current === null}
      <p class="note">This PC now uses other servers: {view.other_servers.join(', ') || 'a mix of them'}.</p>
    {/if}
    {#if !view.can_encrypt}<p class="note">This version of Windows can't encrypt the questions.</p>{/if}
    <div><Button kind="primary" onclick={use} disabled={busy || !chosen || chosen === view.current}>Use this</Button></div>
  {/if}
  <p role="status">{message ?? ''}</p>
</section>

<style>
  section {
    display: grid;
    gap: var(--hu-space-3);
    padding: var(--hu-space-5);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  h2 {
    font: 700 1.125rem / 1.35 var(--hu-font-display);
  }

  .note {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }
</style>
