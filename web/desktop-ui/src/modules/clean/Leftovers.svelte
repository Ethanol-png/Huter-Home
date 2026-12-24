<script lang="ts">
  import { Button, StatusIcon } from '@huter/design-system';

  import type { Leftover } from '../../lib/bindings/pc/Leftover';
  import type { LeftoversFound } from '../../lib/bindings/pc/LeftoversFound';
  import { files, number, size } from '../../lib/pc/words';
  import ActionBar from './ActionBar.svelte';
  import { apps } from './uninstall.svelte';
  import FileName from './FileName.svelte';
  import Tick from './Tick.svelte';

  let { found }: { found: LeftoversFound } = $props();

  const about = (item: Leftover) =>
    ({
      folder: `Folder with ${files(item.items)}`,
      shortcut: 'Shortcut that leads nowhere',
      key: `Settings in the registry, ${number(item.items)} ${item.items === 1 ? 'entry' : 'entries'}`,
    })[item.kind];

  const ticked = $derived([...apps.ticks].map((index) => found.items[index]).filter((item) => item !== undefined));
  const bytes = $derived(ticked.reduce((sum, item) => sum + item.bytes, 0));
</script>

{#if found.items.length === 0}
  <section>
    <h2><StatusIcon status="good" size={24} />{found.app} is gone</h2>
    <p>Hüter found nothing that it left behind and that you can remove.</p>
    <Button onclick={apps.backToList}>Back to the apps</Button>
  </section>
{:else}
  <h2>{found.app} is gone. This stayed behind.</h2>
  <p>
    Look before you tick: a folder can hold saved games, projects or settings that you want to keep. Nothing is ticked
    for you.
  </p>
  <ul>
    {#each found.items as item, index (item.path)}
      <li>
        <Tick
          checked={apps.ticks.has(index)}
          label={item.path}
          onchange={(checked) => (checked ? apps.ticks.add(index) : apps.ticks.delete(index))}
        />
        <div>
          <FileName path={item.path} />
          <span class="kind">{about(item)}</span>
        </div>
        {#if item.kind === 'folder'}<strong>{size(item.bytes)}</strong>{/if}
      </li>
    {/each}
  </ul>
{/if}

{#if found.stays.length > 0}
  <details>
    <summary>{found.stays.length === 1 ? '1 more thing' : `${found.stays.length} more things`} Hüter can't remove</summary>
    <ul class="stays">
      {#each found.stays as { path, reason } (path)}
        <li><strong>{path}</strong>: {reason}</li>
      {/each}
    </ul>
  </details>
{/if}

{#if found.items.length > 0}
  <ActionBar
    count={apps.ticks.size}
    {bytes}
    what="{apps.ticks.size} of {found.items.length} ticked{bytes > 0 ? `, ${size(bytes)}` : ''}"
    error={apps.error}
    action="Clear them up"
    onmove={apps.removeLeftovers}
    onagain={apps.backToList}
    again="Back to the apps"
  />
{/if}

<style>
  section {
    display: grid;
    justify-items: start;
    gap: var(--hu-space-3);
    padding: var(--hu-space-6);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  h2 {
    display: flex;
    align-items: center;
    gap: var(--hu-space-3);
    margin-bottom: var(--hu-space-2);
    font: 700 1.25rem / 1.3 var(--hu-font-display);
    overflow-wrap: anywhere;
  }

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

  .kind {
    color: var(--hu-text-2);
    font-size: var(--hu-size-14);
  }

  strong {
    flex: none;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  details {
    margin-top: var(--hu-space-4);
    color: var(--hu-text-2);
  }

  summary {
    cursor: pointer;
  }

  .stays {
    margin-top: var(--hu-space-2);
    border: 0;
    background: none;
  }

  .stays li {
    display: block;
    padding: var(--hu-space-1) 0;
    border: 0;
    font-size: var(--hu-size-14);
    overflow-wrap: anywhere;
  }
</style>
