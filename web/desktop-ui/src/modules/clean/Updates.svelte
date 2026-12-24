<script lang="ts">
  import { Button } from '@huter/design-system';
  import { onMount } from 'svelte';

  import type { Trouble } from '../../lib/bindings/fixes/Trouble';
  import type { Update } from '../../lib/bindings/updates/Update';
  import { dashboard } from '../../lib/dashboard.svelte';
  import { fixes, trouble } from '../../lib/fixes/api';
  import { reveal } from '../../lib/reveal';

  let updates = $state.raw<Update[] | null>(null);
  let problem = $state.raw<Trouble | null>(null);
  let working = $state<string | null>(null);
  let part = $state<number | null>(null);
  let message = $state<string | null>(null);
  /** The app whose button was clicked, and where it stood, as it leaves the list. */
  let at = $state.raw<{ id: string; index: number }>();

  /** The app that the answer belongs to, while it is listed. */
  const here = $derived(updates?.find((app) => app.id === at?.id)?.id);
  /** Where it stood, if it left the list. */
  const gone = $derived(at && !here && updates ? Math.min(at.index, updates.length) : -1);

  async function load() {
    try {
      updates = await (await fixes()).updates();
    } catch (reason) {
      problem = trouble(reason);
    }
  }

  async function update(app: Update) {
    at = { id: app.id, index: updates?.findIndex((other) => other.id === app.id) ?? 0 };
    working = app.id;
    problem = null;
    message = null;
    try {
      await (await fixes()).make('app.update', { id: app.id, name: app.name }, 'updates.apps', (done) => (part = done));
      message = `Updated ${app.name}.`;
      void dashboard.refresh();
    } catch (reason) {
      problem = trouble(reason);
    } finally {
      await load();
      working = null;
      part = null;
    }
  }

  onMount(load);
</script>

{#snippet outcome()}
  {#if problem}<p role="alert" {@attach reveal}>{problem.title}. {problem.means}</p>{/if}
  {#if message}<p role="status" {@attach reveal}>{message}</p>{/if}
{/snippet}

<p class="note">
  Windows' own package manager downloads each update from the app's maker. Close an app before you update it. An update can't be
  undone.
</p>
{#if !here && gone < 0}{@render outcome()}{/if}
<p role="status">{updates || problem ? '' : 'Looking for newer versions'}</p>
{#if updates}
  <ul>
    {#each updates as app, index (app.id)}
      {#if gone === index}<li>{@render outcome()}</li>{/if}
      <li>
        <div>
          <strong>{app.name}</strong>
          <span>{app.installed} to {app.available}</span>
        </div>
        <Button onclick={() => update(app)} disabled={working !== null}>
          {#if working === app.id}
            {part === null ? 'Installing' : `Downloading, ${Math.round(part * 100)}%`}
          {:else}
            Update <span class="hu-hidden">{app.name}</span>
          {/if}
        </Button>
        {#if here === app.id}<div class="said">{@render outcome()}</div>{/if}
      </li>
    {:else}
      <li>Your apps are up to date.</li>
    {/each}
    {#if gone === updates.length}<li>{@render outcome()}</li>{/if}
  </ul>
{/if}

<style>
  .note {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }

  ul {
    display: grid;
    gap: var(--hu-space-3);
    margin-top: var(--hu-space-3);
  }

  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--hu-space-3);
    padding: var(--hu-space-4);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  li div {
    display: grid;
  }

  li .said {
    flex-basis: 100%;
  }

  li div span {
    color: var(--hu-text-2);
    font-size: var(--hu-size-14);
  }
</style>
