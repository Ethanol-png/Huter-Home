<script lang="ts">
  import { size } from '../../lib/pc/words';
  import ActionBar from './ActionBar.svelte';
  import Done from './Done.svelte';
  import FileName from './FileName.svelte';
  import PlacePicker from './PlacePicker.svelte';
  import Start from './Start.svelte';
  import { bigFiles, places } from './stores.svelte';
  import Tick from './Tick.svelte';
  import Working from './Working.svelte';

  const find = () => bigFiles.find(places.picked ?? 'own');
  const again = () => {
    bigFiles.moved = null;
    bigFiles.found = null;
  };
</script>

{#if bigFiles.error && !bigFiles.found}<p role="alert">{bigFiles.error}</p>{/if}

{#if bigFiles.busy}
  <Working />
{:else if bigFiles.moved}
  <Done moved={bigFiles.moved} onagain={again} />
{:else if bigFiles.found}
  <p>
    The biggest files first. Hüter doesn't know which ones you still need, so nothing is ticked.
    {#if bigFiles.found.unreadable_folders > 0}
      {bigFiles.found.unreadable_folders} folders couldn't be read, so some files may be missing here.
    {/if}
  </p>
  <ul>
    {#each bigFiles.found.files as file, index (file.path)}
      <li>
        <Tick
          checked={bigFiles.ticks.has(index)}
          disabled={!file.can_be_picked}
          label={file.path}
          onchange={(checked) => (checked ? bigFiles.ticks.add(index) : bigFiles.ticks.delete(index))}
        />
        <div>
          <FileName path={file.path} />
          {#if !file.can_be_picked}<span class="why">Belongs to Windows, an app or an encrypted drive. Hüter only shows it.</span>{/if}
          {#if file.bytes_on_disk === 0}<span class="why">Only in the cloud. It takes no space here.</span>{/if}
        </div>
        <strong>{size(file.bytes)}</strong>
      </li>
    {:else}
      <li>No files were found here.</li>
    {/each}
  </ul>
  <ActionBar
    count={bigFiles.ticks.size}
    bytes={bigFiles.bytes}
    error={bigFiles.error}
    onmove={bigFiles.remove}
    onagain={again}
  />
{:else}
  <Start
    title="Find the biggest files"
    text="Lists the 100 biggest files, so that you can decide which ones you no longer need."
    action="Find big files"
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
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  li {
    display: flex;
    gap: var(--hu-space-4);
    padding: var(--hu-space-3) var(--hu-space-5);
  }

  li + li {
    border-top: 1px solid var(--hu-border);
  }

  div {
    flex: 1;
    min-width: 0;
  }

  .why {
    color: var(--hu-text-2);
    font-size: var(--hu-size-14);
  }

  strong {
    flex: none;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
</style>
