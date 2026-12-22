<!-- The folders on the way to the one that is shown. -->
<script lang="ts">
  import { Button } from '@huter/design-system';

  import { crumbs } from './files';

  interface Props {
    folder: string;
    /** What the top is called. */
    top: string;
    onpick: (folder: string) => void;
  }

  let { folder, top, onpick }: Props = $props();
</script>

<nav aria-label="Folder">
  <ol>
    {#each [{ name: top, path: '' }, ...crumbs(folder)] as crumb (crumb.path)}
      <li>
        {#if crumb.path === folder}
          <span aria-current="location">{crumb.name}</span>
        {:else}
          <Button kind="quiet" onclick={() => onpick(crumb.path)}>{crumb.name}</Button>
        {/if}
      </li>
    {/each}
  </ol>
</nav>

<style>
  ol {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-2);
  }

  li:not(:first-child)::before {
    content: '/' / '';
    margin-right: var(--hu-space-2);
    color: var(--hu-text-3);
  }

  [aria-current] {
    font-weight: 600;
    font-size: var(--hu-size-14);
  }
</style>
