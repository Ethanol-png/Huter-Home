<script lang="ts">
  import { Button, Pill } from '@huter/design-system';
  import { onMount } from 'svelte';

  import type { QuarantineItem } from '../../lib/bindings/scan/QuarantineItem';
  import { moment, size } from '../../lib/pc/words';
  import { reveal } from '../../lib/reveal';
  import { kindOf, kinds } from '../../lib/scan/words';
  import Confirm from '../clean/Confirm.svelte';
  import FileName from '../clean/FileName.svelte';
  import { quarantine } from './store.svelte';

  onMount(quarantine.load);

  const items = $derived(quarantine.items ?? []);
  /** The item that the answer to a click belongs to, while it is listed. */
  const here = $derived(items.find((item) => item.id === quarantine.at?.id)?.id);
  /** Where it stood, if it left the list. */
  const gone = $derived(quarantine.at && !here && items.length ? Math.min(quarantine.at.index, items.length) : -1);
</script>

{#snippet outcome()}
  {#if quarantine.error}<p role="alert" {@attach reveal}>{quarantine.error}</p>{/if}
  {#if quarantine.message}<p role="status" {@attach reveal}>{quarantine.message}</p>{/if}
{/snippet}

{#snippet list(shown: QuarantineItem[])}
  {#if shown.length}
    <ul aria-label="Files in quarantine">
      {#each shown as item (item.id)}
        <li>
          <FileName path={item.path} />
          <p><Pill>{kinds[kindOf(item)].label}</Pill> {size(item.bytes)}, since {moment(item.since)}</p>
          {#if item.state === 'still-there'}
            <p><strong>The original is still in its old place.</strong> Moving it was interrupted. Scan again to finish.</p>
          {/if}
          <div>
            <Confirm
              action="Put it back"
              warning="Only do this if you are sure that the file is safe. Scans won't report it again."
              confirm="Put it back"
              keep="Leave it here"
              onconfirm={() => quarantine.restore(item)}
              disabled={quarantine.busy}
            />
            {#if quarantine.taken.has(item.id)}
              <Button onclick={() => quarantine.restore(item, true)} disabled={quarantine.busy}>
                Put it next to the newer file
              </Button>
            {/if}
            <Confirm
              action="Delete it"
              warning="This deletes the file for good. It can't be undone."
              confirm="Delete for good"
              keep="Leave it here"
              onconfirm={() => quarantine.remove(item)}
              disabled={quarantine.busy}
            />
          </div>
          {#if here === item.id}{@render outcome()}{/if}
        </li>
      {/each}
    </ul>
  {/if}
{/snippet}

{#if !here && gone < 0}{@render outcome()}{/if}

{#if quarantine.items?.length === 0}
  <p>Nothing is in quarantine.</p>
{:else if quarantine.items}
  <p>These files are stored encrypted, so they can't run. They stay here until you decide.</p>
  {#if gone < 0}
    {@render list(items)}
  {:else}
    <!-- What became of the removed item is said where it stood. -->
    {@render list(items.slice(0, gone))}
    {@render outcome()}
    {@render list(items.slice(gone))}
  {/if}
{/if}

<style>
  p {
    max-width: 68ch;
    color: var(--hu-text-2);
  }

  p + ul,
  ul + p,
  p + p {
    margin-top: var(--hu-space-4);
  }

  ul {
    display: grid;
    gap: var(--hu-space-3);
  }

  li {
    display: grid;
    gap: var(--hu-space-2);
    padding: var(--hu-space-4) var(--hu-space-5);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  li p {
    margin: 0;
  }

  div {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-3);
  }
</style>
