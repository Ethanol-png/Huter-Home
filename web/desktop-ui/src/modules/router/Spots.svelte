<script lang="ts">
  import { Button, FindingCard } from '@huter/design-system';

  import type { Here } from '../../lib/bindings/router/Here';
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
          <Button kind="primary" disabled={busy} onclick={() => act(() => api.fix(finding.id))}>
            {finding.words.button}
          </Button>
        {/snippet}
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

  p {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }
</style>
