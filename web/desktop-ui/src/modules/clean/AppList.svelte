<script lang="ts">
  import { Select } from '@huter/design-system';
  import { onMount } from 'svelte';

  import type { InstalledApp } from '../../lib/bindings/pc/InstalledApp';
  import { date, size } from '../../lib/pc/words';
  import { reveal } from '../../lib/reveal';
  import { apps } from './uninstall.svelte';
  import Confirm from './Confirm.svelte';

  onMount(apps.load);

  let wanted = $state('');
  let order = $state<string | null>('name');

  const ORDERS: Record<string, (a: InstalledApp, b: InstalledApp) => number> = {
    name: (a, b) => a.name.localeCompare(b.name),
    size: (a, b) => (b.bytes ?? 0) - (a.bytes ?? 0),
    newest: (a, b) => (b.installed_on ?? '').localeCompare(a.installed_on ?? ''),
  };

  const shown = $derived.by(() => {
    const words = wanted.trim().toLowerCase();
    return (apps.installed ?? [])
      .filter((app) => `${app.name} ${app.publisher ?? ''}`.toLowerCase().includes(words))
      .sort(ORDERS[order ?? 'name']);
  });

  const about = (app: InstalledApp) =>
    [app.publisher, app.version && `Version ${app.version}`, app.installed_on && `Installed ${date(app.installed_on)}`]
      .filter(Boolean)
      .join(', ');
</script>

{#if apps.installed}
  <p>
    Hüter starts the uninstaller that came with the app, then finds what it leaves behind. Apps from the Microsoft Store
    aren't listed, because Windows removes those completely by itself.
  </p>
  <div class="tools">
    <label>
      <span>Search apps</span>
      <input type="search" bind:value={wanted} autocomplete="off" spellcheck="false" />
    </label>
    <Select
      label="Order"
      options={[
        { value: 'name', label: 'By name' },
        { value: 'size', label: 'Biggest first' },
        { value: 'newest', label: 'Newest first' },
      ]}
      bind:value={order}
    />
  </div>
  <ul>
    {#each shown as app (app.id)}
      <li>
        <div class="about">
          <h2>{app.name}</h2>
          <p>{about(app)}</p>
        </div>
        {#if app.bytes}<span class="size">{size(app.bytes)}</span>{/if}
        {#if app.can_uninstall}
          <Confirm
            action="Remove"
            label="Remove {app.name}"
            warning="This starts the uninstaller that came with {app.name}. Hüter can't bring the app back.{app.for_everyone
              ? ' Windows may ask for administrator rights.'
              : ''}"
            confirm="Start the uninstaller"
            keep="Keep it"
            onconfirm={() => apps.uninstall(app)}
          />
        {:else}
          <span class="none">Has no uninstaller</span>
        {/if}
        {#if apps.at === app.id && apps.error}<p class="problem" role="alert" {@attach reveal}>{apps.error}</p>{/if}
      </li>
    {:else}
      <li>{wanted ? 'No app has that name.' : 'Windows lists no installed apps.'}</li>
    {/each}
  </ul>
{:else if !apps.error}
  <p>Reading the list of apps.</p>
{/if}

<style>
  p {
    max-width: 68ch;
    margin-bottom: var(--hu-space-4);
    color: var(--hu-text-2);
  }

  .tools {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 220px), 1fr));
    align-items: end;
    gap: var(--hu-space-4);
    max-width: 600px;
    margin-bottom: var(--hu-space-4);
  }

  label span {
    display: block;
    margin-bottom: var(--hu-space-2);
    font-weight: 600;
    font-size: var(--hu-size-14);
  }

  input {
    width: 100%;
    min-height: 44px;
    padding: 0 var(--hu-space-4);
    border: 1.5px solid var(--hu-border-strong);
    border-radius: var(--hu-radius-control);
    background: var(--hu-card);
    color: var(--hu-text);
    font: inherit;
  }

  ul {
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-3) var(--hu-space-4);
    padding: var(--hu-space-3) var(--hu-space-5);
  }

  li + li {
    border-top: 1px solid var(--hu-border);
  }

  .about {
    flex: 1 1 240px;
    min-width: 0;
  }

  h2 {
    font: 600 1rem / 1.5 var(--hu-font-body);
    overflow-wrap: anywhere;
  }

  .about p {
    margin: 0;
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
    overflow-wrap: anywhere;
  }

  .problem {
    flex-basis: 100%;
    margin: 0;
  }

  .size {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  .none {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }
</style>
