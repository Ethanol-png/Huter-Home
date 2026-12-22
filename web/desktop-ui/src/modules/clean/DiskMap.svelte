<script lang="ts">
  import { Button } from '@huter/design-system';

  import MapRow from './MapRow.svelte';
  import PlacePicker from './PlacePicker.svelte';
  import Start from './Start.svelte';
  import { diskMap, places } from './stores.svelte';
  import Working from './Working.svelte';

  const find = () => diskMap.find(places.picked ?? 'own');
  const unreadable = $derived((diskMap.found ?? []).reduce((sum, folder) => sum + folder.unreadable_folders, 0));
</script>

{#if diskMap.error}<p role="alert">{diskMap.error}</p>{/if}

{#if diskMap.busy}
  <Working />
{:else if diskMap.found}
  <p>
    Open a folder to see what is in it. This only shows sizes and changes nothing.
    {#if unreadable > 0}
      {unreadable} folders couldn't be read, so their size is missing.
    {/if}
  </p>
  <ul>
    {#each diskMap.found as folder (folder.name)}
      <MapRow {folder} total={folder.bytes} open />
    {/each}
  </ul>
  <Button onclick={() => (diskMap.found = null)}>Look again</Button>
{:else}
  <Start
    title="See what takes the space"
    text="Measures every folder and shows the biggest ones first."
    action="Measure folders"
    onstart={find}
  >
    <PlacePicker />
  </Start>
{/if}

<style>
  p {
    max-width: 68ch;
    margin-bottom: var(--hu-space-4);
    color: var(--hu-text-2);
  }

  ul {
    margin-bottom: var(--hu-space-4);
    padding: var(--hu-space-3) var(--hu-space-5);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }
</style>
