<!-- Offers to scan: while files are held over the window, and when a USB drive
     arrives. Nothing is scanned until the person drops or clicks. -->
<script lang="ts">
  import { onMount } from 'svelte';

  import { onDropOver } from '../lib/scan/api';

  let over = $state(false);

  onMount(() => onDropOver((now) => (over = now)));
</script>

{#if over}
  <!-- Only for the eyes: a drop is made with the mouse. It lets the drop through. -->
  <div class="drop" aria-hidden="true"><strong>Drop to scan</strong></div>
{/if}

<style>
  .drop {
    position: fixed;
    z-index: 10;
    inset: 0;
    display: grid;
    place-items: center;
    border: 3px dashed var(--hu-accent);
    background: color-mix(in srgb, var(--hu-panel) 90%, transparent);
    pointer-events: none;
  }

  strong {
    font: 900 2rem / 1.2 var(--hu-font-display);
  }
</style>
