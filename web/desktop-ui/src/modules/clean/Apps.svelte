<script lang="ts">
  import { Button } from '@huter/design-system';

  import { href } from '../../lib/route.svelte';
  import AppList from './AppList.svelte';
  import { apps } from './uninstall.svelte';
  import Done from './Done.svelte';
  import Leftovers from './Leftovers.svelte';
  import Unused from './Unused.svelte';
  import Working from './Working.svelte';

  /** An error that belongs to a button further down is said there. */
  const atTop = $derived(!apps.at && !(apps.found && apps.found.items.length > 0));
</script>

{#if apps.error && atTop}<p role="alert">{apps.error}</p>{/if}

{#if apps.busy}
  <Working />
{:else if apps.waiting}
  <section aria-busy="true">
    <h2>{apps.removing?.name} is being removed</h2>
    <p>
      Follow the steps in the window of its uninstaller. Once the app is gone, Hüter looks for what it left behind and
      shows you.
    </p>
    <Button onclick={apps.uninstallerClosed}>I closed the uninstaller</Button>
  </section>
{:else if apps.moved}
  <Done moved={apps.moved} onagain={apps.backToList} again="Back to the apps">
    {#if apps.keys > 0}
      <p>
        {apps.keys === 1 ? '1 registry key was' : `${apps.keys} registry keys were`} removed. The
        <a href={href('undo')}>undo history</a> can write {apps.keys === 1 ? 'it' : 'them'} back.
      </p>
    {/if}
    {#each apps.keysLeft as { path, reason } (path)}
      <p>{path} stays, because {reason}.</p>
    {/each}
  </Done>
{:else if apps.found}
  <Leftovers found={apps.found} />
{:else}
  <AppList />
  <Unused />
{/if}

<style>
  section {
    display: grid;
    justify-items: start;
    gap: var(--hu-space-3);
    padding: var(--hu-space-6);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  h2 {
    font: 700 1.25rem / 1.3 var(--hu-font-display);
  }

  p {
    max-width: 62ch;
    color: var(--hu-text-2);
    overflow-wrap: anywhere;
  }

  p[role='alert'] {
    margin-bottom: var(--hu-space-4);
    color: var(--hu-text);
  }

  a {
    color: var(--hu-accent-text);
  }
</style>
