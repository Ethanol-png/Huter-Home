<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    title: string;
    /** Shown on the right of the title. */
    aside?: Snippet;
    children: Snippet;
  }

  let { title, aside, children }: Props = $props();

  const id = $props.id();
</script>

<section aria-labelledby={id}>
  <header>
    <h2 {id}>{title}</h2>
    {@render aside?.()}
  </header>
  {@render children()}
</section>

<style>
  section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--hu-space-4);
    padding: var(--hu-space-5);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--hu-space-3);
  }

  h2 {
    font: 700 1.125rem / 1.35 var(--hu-font-display);
    overflow-wrap: anywhere;
  }
</style>
