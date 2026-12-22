<script lang="ts">
  import { splitPath } from '../../lib/pc/words';

  let { path }: { path: string } = $props();

  const parts = $derived(splitPath(path));
</script>

<span class="name">{parts.name}</span>
<span class="folder">{parts.folder}</span>

<style>
  span {
    display: block;
    overflow-wrap: anywhere;
  }

  .name {
    font-weight: 600;
  }

  .folder {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }
</style>
