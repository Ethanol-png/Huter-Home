<script lang="ts">
  import type { MapFolder } from '../../lib/bindings/pc/MapFolder';
  import { size } from '../../lib/pc/words';
  import MapRow from './MapRow.svelte';

  interface Props {
    folder: MapFolder;
    /** Size of the folder at the top, which all bars are measured against. */
    total: number;
    open?: boolean;
  }

  let { folder, total, open = false }: Props = $props();

  const share = $derived(total === 0 ? 0 : (folder.bytes / total) * 100);
  const rest = $derived(folder.bytes - folder.folders.reduce((sum, below) => sum + below.bytes, 0));
</script>

{#snippet row()}
  <span class="name">{folder.name}</span>
  <span class="size">{size(folder.bytes)}</span>
  <span class="bar" aria-hidden="true"><span style:width="{share}%"></span></span>
{/snippet}

<li>
  {#if folder.folders.length > 0}
    <details {open}>
      <summary><span class="row">{@render row()}</span></summary>
      <ul>
        {#each folder.folders as below (below.name)}
          <MapRow folder={below} {total} />
        {/each}
        {#if rest > folder.bytes * 0.01}
          <li class="row rest">
            <span class="name">Everything else</span>
            <span class="size">{size(rest)}</span>
          </li>
        {/if}
      </ul>
    </details>
  {:else}
    <div class="row leaf">{@render row()}</div>
  {/if}
</li>

<style>
  .row {
    display: inline-grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 4px var(--hu-space-4);
    width: calc(100% - 24px);
    padding: 8px 0;
    vertical-align: middle;
  }

  .leaf,
  .rest {
    display: grid;
    margin-left: 16px;
  }

  summary {
    cursor: pointer;
  }

  ul {
    margin-left: 7px;
    padding-left: var(--hu-space-4);
    border-left: 1px solid var(--hu-border);
  }

  .name {
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  .rest .name {
    color: var(--hu-text-3);
    font-weight: 400;
  }

  .size {
    font-variant-numeric: tabular-nums;
  }

  .bar {
    grid-column: 1 / -1;
    height: 6px;
    overflow: hidden;
    border-radius: var(--hu-radius-pill);
    background: var(--hu-chip);
  }

  .bar span {
    display: block;
    height: 100%;
    min-width: 2px;
    background: var(--hu-accent);
  }
</style>
