<script lang="ts">
  import { Button, FindingCard } from '@huter/design-system';

  import type { Here } from '../../lib/bindings/router/Here';
  import { reveal } from '../../lib/reveal';
  import Note from '../drive/Note.svelte';
  import type { RouterApi } from './api';
  import type { Act } from './types';

  interface Props {
    api: RouterApi;
    here: Here;
    busy: boolean;
    act: Act;
  }

  let { api, here, busy, act }: Props = $props();

  /** What went wrong with one repair, shown with it. */
  let failed = $state.raw<{ id: string; text: string }>();

  async function fix(id: string) {
    failed = undefined;
    const text = await act(() => api.fix(id));
    if (text) failed = { id, text };
  }
</script>

{#if here.findings.length === 0}
  <Note status="good">Hüter found no weak spots on your router.</Note>
{:else}
  <ul>
    {#each here.findings as finding (finding.id)}
      <li>
        <FindingCard
          status={finding.status}
          title={finding.words.title}
          means={finding.words.means}
          willDo={finding.words.will_do}
          byPerson={finding.words.button === null}
          actions={finding.words.button ? button : undefined}
        />
        {#snippet button()}
          <Button kind="primary" disabled={busy} onclick={() => fix(finding.id)}>
            {finding.words.button}
          </Button>
        {/snippet}
        {#if failed?.id === finding.id}
          <div class="wrong" {@attach reveal}><Note status="attention">{failed.text}</Note></div>
        {/if}
      </li>
    {/each}
  </ul>
  <p>Before each change the router saves a copy of its settings. If this PC can't reach it afterwards, it goes back by itself.</p>
{/if}

<style>
  ul {
    display: grid;
    gap: var(--hu-space-4);
  }

  .wrong {
    margin-top: var(--hu-space-2);
  }

  p {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }
</style>
