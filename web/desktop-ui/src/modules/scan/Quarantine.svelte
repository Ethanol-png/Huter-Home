<script lang="ts">
  import { Button, Pill } from '@huter/design-system';
  import { onMount } from 'svelte';

  import { moment, size } from '../../lib/pc/words';
  import { kindOf, kinds } from '../../lib/scan/words';
  import Confirm from '../clean/Confirm.svelte';
  import FileName from '../clean/FileName.svelte';
  import { quarantine } from './store.svelte';

  onMount(quarantine.load);
</script>

{#if quarantine.error}<p role="alert">{quarantine.error}</p>{/if}
<p role="status" class={{ empty: !quarantine.message }}>{quarantine.message ?? ''}</p>

{#if quarantine.items?.length === 0}
  <p>Nothing is in quarantine.</p>
{:else if quarantine.items}
  <p>These files are stored encrypted, so they can't run. They stay here until you decide.</p>
  <ul aria-label="Files in quarantine">
    {#each quarantine.items as item (item.id)}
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
      </li>
    {/each}
  </ul>
{/if}

<style>
  p {
    max-width: 68ch;
    color: var(--hu-text-2);
  }

  .empty {
    display: none;
  }

  p + ul,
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
