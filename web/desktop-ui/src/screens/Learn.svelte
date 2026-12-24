<script lang="ts">
  import { onMount } from 'svelte';

  import { privacyApi, why, type Card } from '../modules/privacy/api';

  let cards = $state.raw<Card[]>([]);
  let error = $state<string | null>(null);

  onMount(async () => {
    try {
      cards = await (await privacyApi()).learn();
    } catch (reason) {
      error = why(reason);
    }
  });
</script>

{#if error}<p role="alert">{error}</p>{/if}
<ul>
  {#each cards as card (card.id)}
    <li>
      <h2>{card.title}</h2>
      <p>{card.means}</p>
    </li>
  {/each}
</ul>

<style>
  ul {
    display: grid;
    gap: var(--hu-space-4);
  }

  li {
    padding: var(--hu-space-5);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
    overflow-wrap: anywhere;
  }

  h2 {
    font: 700 1.125rem / 1.35 var(--hu-font-display);
  }

  p {
    max-width: 68ch;
    margin-top: var(--hu-space-2);
    color: var(--hu-text-2);
  }
</style>
