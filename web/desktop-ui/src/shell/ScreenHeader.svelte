<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    title: string;
    intro: string;
    /** Shown on the right. */
    children?: Snippet;
  }

  let { title, intro, children }: Props = $props();
</script>

<header>
  <div>
    <h1>{title}</h1>
    <p>{intro}</p>
  </div>
  {@render children?.()}
</header>

<style>
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 12px 24px;
    margin-bottom: 17px;
  }

  h1 {
    font: 900 1.75rem / 1.1 var(--hu-font-display);
  }

  p {
    margin-top: 6px;
    color: var(--hu-text-3);
    font-size: 0.875rem;
    line-height: 1.4;
  }
</style>
