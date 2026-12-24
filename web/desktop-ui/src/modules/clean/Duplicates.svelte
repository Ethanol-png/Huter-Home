<script lang="ts">
  import { Pill } from '@huter/design-system';

  import { day, number, size, splitPath } from '../../lib/pc/words';
  import ActionBar from './ActionBar.svelte';
  import Done from './Done.svelte';
  import FileName from './FileName.svelte';
  import PlacePicker from './PlacePicker.svelte';
  import Start from './Start.svelte';
  import { places, sameFiles } from './stores.svelte';
  import Tick from './Tick.svelte';
  import Working from './Working.svelte';

  /** Thousands of sets would make the page crawl. The biggest come first. */
  const STEP = 50;
  let shown = $state(STEP);

  const find = () => sameFiles.find(places.picked ?? 'own');
  const again = () => {
    sameFiles.moved = null;
    sameFiles.found = null;
    shown = STEP;
  };
</script>

{#if sameFiles.error && !sameFiles.found}<p role="alert">{sameFiles.error}</p>{/if}

{#if sameFiles.busy}
  <Working />
{:else if sameFiles.moved}
  <Done moved={sameFiles.moved} onagain={again} />
{:else if sameFiles.found}
  {const { sets, stopped, unreadable_folders } = $derived(sameFiles.found)}
  <p>
    {#if sets.length > 0}
      These files have exactly the same content. Tick the copies you don't need. One of each always stays.
    {:else}
      No files with the same content were found here.
    {/if}
    {#if stopped}You stopped before the end, so there may be more.{/if}
    {#if unreadable_folders > 0}{unreadable_folders} folders couldn't be read.{/if}
  </p>
  {#each sets.slice(0, shown) as set, index (set.copies[0]?.path)}
    {const last = $derived(sameFiles.left(index, set.copies.length) === 1)}
    <section aria-label={splitPath(set.copies[0]?.path ?? '').name}>
      <h2>{set.copies.length} copies, {size(set.bytes_each)} each</h2>
      <ul>
        {#each set.copies as copy, place (copy.path)}
          {const key = $derived(`${index}/${place}`)}
          {const ticked = $derived(sameFiles.ticks.has(key))}
          <li>
            <Tick
              checked={ticked}
              disabled={last && !ticked}
              label={copy.path}
              onchange={(checked) => (checked ? sameFiles.ticks.add(key) : sameFiles.ticks.delete(key))}
            />
            <div>
              <FileName path={copy.path} />
            </div>
            {#if last && !ticked}
              <Pill>Stays</Pill>
            {:else if copy.likely_original}
              <Pill>Likely the original</Pill>
            {/if}
            <span class="date">{day(copy.modified * 1000)}</span>
          </li>
        {/each}
      </ul>
    </section>
  {/each}
  {#if sets.length > shown}
    <button type="button" class="more" onclick={() => (shown += STEP)}>
      Show more ({number(sets.length - shown)} left)
    </button>
  {/if}
  <ActionBar
    count={sameFiles.ticks.size}
    bytes={sameFiles.bytes}
    error={sameFiles.error}
    onmove={sameFiles.remove}
    onagain={again}
  />
{:else}
  <Start
    title="Find files you have twice"
    text="Compares files of 100 KB and more by their content, not their name. The files stay on this PC. Hüter ticks nothing for you and never removes the last copy."
    action="Find duplicates"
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

  section {
    margin-bottom: var(--hu-space-4);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  h2 {
    padding: var(--hu-space-3) var(--hu-space-5);
    color: var(--hu-text-2);
    font: 700 0.9375rem / 1.35 var(--hu-font-display);
  }

  li {
    display: flex;
    align-items: start;
    gap: var(--hu-space-4);
    padding: var(--hu-space-3) var(--hu-space-5);
    border-top: 1px solid var(--hu-border);
  }

  div {
    flex: 1;
    min-width: 0;
  }

  .date {
    flex: none;
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
    line-height: 24px;
  }

  .more {
    padding: 0;
    border: 0;
    background: none;
    color: var(--hu-accent-text);
    font-weight: 600;
    cursor: pointer;
  }
</style>
