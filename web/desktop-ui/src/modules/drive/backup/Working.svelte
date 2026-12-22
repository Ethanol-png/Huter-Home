<!-- How far a backup, restore or check is, with a way to stop it. -->
<script lang="ts">
  import { Button } from '@huter/design-system';

  import { size } from '../api';
  import type { BackupApi } from './api';
  import { backups } from './store.svelte';

  let { api }: { api: BackupApi } = $props();

  const id = $props.id();
  const doing = $derived(backups.doing);
  const progress = $derived(doing?.progress);
</script>

{#if doing}
  <div>
    <p {id} role="status">{doing.stopping ? 'Stopping…' : `${doing.what}…`}</p>
    {#if progress && progress.total > 0}
      <progress aria-labelledby={id} max={progress.total} value={progress.done}></progress>
      <p class="hint">{size(progress.done)} of {size(progress.total)}</p>
    {:else}
      <progress aria-labelledby={id}></progress>
    {/if}
    {#if doing.stoppable}
      <span><Button disabled={doing.stopping} onclick={() => backups.stop(api)}>Stop</Button></span>
    {/if}
  </div>
{/if}

<style>
  div {
    display: grid;
    gap: var(--hu-space-2);
    padding: var(--hu-space-4);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-control);
    background: var(--hu-panel);
  }

  progress {
    width: 100%;
    height: 8px;
    accent-color: var(--hu-accent);
  }

  .hint {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }
</style>
