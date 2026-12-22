<script lang="ts">
  import { href, route } from '../../lib/route.svelte';
  import Guide from './Guide.svelte';
  import Permissions from './Permissions.svelte';
  import Photos from './Photos.svelte';
  import Settings from './Settings.svelte';

  const PARTS = [
    { id: '', title: 'Settings' },
    { id: 'apps', title: 'App permissions' },
    { id: 'photos', title: 'Photo cleaner' },
    { id: 'opt-out', title: 'Opt out' },
    { id: 'leaks', title: 'If your details leak' },
  ] as const;

  const part = $derived(PARTS.find((p) => p.id === route.part)?.id ?? '');
</script>

<nav aria-label="Privacy">
  <ul>
    {#each PARTS as { id, title } (id)}
      <li><a href={href('privacy', id)} aria-current={id === part ? 'page' : undefined}>{title}</a></li>
    {/each}
  </ul>
</nav>

<div class="part">
  {#if part === 'apps'}
    <Permissions />
  {:else if part === 'photos'}
    <Photos />
  {:else if part === 'opt-out'}
    {#key part}<Guide id="data-brokers-au" />{/key}
  {:else if part === 'leaks'}
    {#key part}<Guide id="breach" />{/key}
  {:else}
    <Settings />
  {/if}
</div>

<style>
  nav {
    margin-bottom: var(--hu-space-4);
    border-bottom: 1px solid var(--hu-border);
  }

  ul {
    display: flex;
    flex-wrap: wrap;
    gap: 0 var(--hu-space-5);
  }

  a {
    display: block;
    padding: 10px 2px;
    border-bottom: 3px solid transparent;
    color: var(--hu-text-2);
    font: 700 0.9375rem / 1.3 var(--hu-font-display);
    text-decoration: none;
  }

  a:hover {
    color: var(--hu-text);
  }

  a[aria-current] {
    border-color: var(--hu-accent);
    color: var(--hu-text);
  }

  .part {
    max-width: 960px;
  }
</style>
