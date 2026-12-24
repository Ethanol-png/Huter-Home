<script lang="ts">
  import { Icon } from '@huter/design-system';

  import { dashboard } from '../lib/dashboard.svelte';
  import { href } from '../lib/route.svelte';
  import { search } from '../lib/search';

  let query = $state('');
  let focused = $state(false);
  let box: HTMLElement;

  const trimmed = $derived(query.trim());
  const results = $derived(search(trimmed, dashboard.findings));
  const open = $derived(focused && trimmed !== '');
</script>

<search
  bind:this={box}
  onfocusin={() => (focused = true)}
  onfocusout={(event) => {
    if (!box.contains(event.relatedTarget as Node | null)) focused = false;
  }}
>
  <label>
    <Icon name="search" size={16} />
    <span class="hu-hidden">Search settings and checks</span>
    <input
      type="search"
      placeholder="Search settings and checks"
      bind:value={query}
      onkeydown={(event) => {
        if (event.key === 'Escape') query = '';
      }}
    />
  </label>
  <p class="hu-hidden" role="status">
    {#if open}{results.length === 0 ? 'Nothing found' : `${results.length} found`}{/if}
  </p>
  {#if open}
    <ul>
      {#each results as result (result.page + result.title)}
        <li>
          <a href={href(result.page, result.part)} onclick={() => (query = '')}>
            <strong>{result.title}</strong><span>{result.where}</span>
          </a>
        </li>
      {:else}
        <li class="none">Nothing found for “{trimmed}”.</li>
      {/each}
    </ul>
  {/if}
</search>

<style>
  search {
    position: relative;
    width: min(300px, 100%);
  }

  label {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 36px;
    padding: 0 16px;
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-pill);
    background: var(--hu-panel);
    color: var(--hu-text-3);
  }

  label:focus-within {
    outline: 2px solid var(--hu-focus);
  }

  input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: none;
    background: transparent;
    color: var(--hu-text);
    font-size: 0.8125rem;
  }

  input::placeholder {
    color: var(--hu-text-3);
    opacity: 1;
  }

  ul {
    position: absolute;
    z-index: 5;
    top: calc(100% + 6px);
    right: 0;
    left: 0;
    padding: 6px;
    border: 1px solid var(--hu-border-strong);
    border-radius: var(--hu-radius-control);
    background: var(--hu-panel);
    box-shadow: 0 12px 32px rgb(0 0 0 / 35%);
    font-size: 0.8125rem;
  }

  a,
  .none {
    display: grid;
    padding: 8px 10px;
    border-radius: 6px;
    text-decoration: none;
    color: inherit;
  }

  a:hover {
    background: var(--hu-raised);
  }

  strong {
    font-weight: 600;
  }

  a span,
  .none {
    color: var(--hu-text-3);
  }
</style>
