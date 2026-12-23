<!-- Offers to scan: while files are held over the window, and when a USB drive
     arrives. Nothing is scanned until the person drops or clicks. -->
<script lang="ts">
  import { Button } from '@huter/design-system';
  import { onMount } from 'svelte';

  import type { StickOffer } from '../lib/bindings/watch/StickOffer';
  import { href } from '../lib/route.svelte';
  import { onApp, onDropOver } from '../lib/scan/api';
  import { scan } from '../modules/scan/store.svelte';

  let over = $state(false);
  let stick = $state.raw<StickOffer | null>(null);
  let error = $state<string | null>(null);

  onMount(() => onDropOver((now) => (over = now)));
  onMount(() =>
    onApp<StickOffer>('stick-arrived', (offer) => {
      stick = offer;
      error = null;
    }),
  );

  async function scanStick(about: string) {
    error = null;
    try {
      await scan.startStick(about);
      stick = null;
      location.hash = href('scan');
    } catch (reason) {
      error = String(reason);
    }
  }
</script>

<div class="offer" aria-live="polite">
  {#if stick}
    {const { about, title } = $derived(stick)}
    <div class="bar">
      <p>
        <strong>{title}</strong>
        {error ?? 'Scan it for known malware? Nothing on it is changed.'}
      </p>
      <Button kind="primary" onclick={() => scanStick(about)}>Scan it</Button>
      <Button onclick={() => (stick = null)}>Not now</Button>
    </div>
  {/if}
</div>

{#if over}
  <!-- Only for the eyes: a drop is made with the mouse. It lets the drop through. -->
  <div class="drop" aria-hidden="true"><strong>Drop to scan</strong></div>
{/if}

<style>
  .offer {
    position: fixed;
    z-index: 9;
    right: var(--hu-space-5);
    bottom: var(--hu-space-5);
    max-width: calc(100vw - 2 * var(--hu-space-5));
  }

  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-3);
    max-width: 520px;
    padding: var(--hu-space-4) var(--hu-space-5);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-raised);
    overflow-wrap: anywhere;
  }

  .bar p {
    display: grid;
    flex-basis: 100%;
  }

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
