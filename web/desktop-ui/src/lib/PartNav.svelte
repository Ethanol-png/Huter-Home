<script lang="ts">
  import { href, type Page } from './route.svelte';

  interface Props {
    page: Page;
    /** Names the list for screen readers. */
    label: string;
    parts: readonly { id: string; title: string }[];
    current: string;
  }

  let { page, label, parts, current }: Props = $props();
</script>

<!-- The parts of a screen that has several. -->
<nav aria-label={label}>
  <ul>
    {#each parts as { id, title } (id)}
      <li>
        <a href={href(page, id)} aria-current={id === current ? 'page' : undefined}>{title}</a>
      </li>
    {/each}
  </ul>
</nav>

<style>
  nav {
    margin: var(--hu-space-5) 0 var(--hu-space-4);
    border-bottom: 1px solid var(--hu-border);
  }

  nav ul {
    display: flex;
    flex-wrap: wrap;
    gap: 0 var(--hu-space-5);
  }

  nav a {
    display: block;
    padding: 10px 2px;
    border-bottom: 3px solid transparent;
    color: var(--hu-text-2);
    font: 700 0.9375rem / 1.3 var(--hu-font-display);
    text-decoration: none;
  }

  nav a:hover {
    color: var(--hu-text);
  }

  nav a[aria-current] {
    border-color: var(--hu-accent);
    color: var(--hu-text);
  }
</style>
