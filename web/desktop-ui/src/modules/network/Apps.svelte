<script lang="ts">
  import { onMount } from 'svelte';
  import { Button, Pill } from '@huter/design-system';

  import type { App } from '../../lib/bindings/network/App';
  import { reveal } from '../../lib/reveal';
  import Card from '../drive/Card.svelte';
  import Note from '../drive/Note.svelte';
  import type { Apps, NetworkApi, Protection } from './api';
  import { country, sentence } from './words';

  interface Props {
    api: NetworkApi;
    /** How many apps used the network for the first time. */
    count: number;
  }

  let { api, count = $bindable() }: Props = $props();

  let now = $state.raw<Apps>();
  let protection = $state.raw<Protection>();
  let names = $state<Record<string, string>>({});
  let busy = $state(false);
  let error = $state('');
  /** What went wrong with one app, shown with it. */
  let failed = $state.raw<{ app: string; text: string }>();

  const isNew = (app: App) => !!app.path && !!now?.new.includes(app.path);
  const apps = $derived([...(now?.apps ?? [])].sort((a, b) => Number(isNew(b)) - Number(isNew(a))));
  const rule = (app: App) =>
    protection?.rules.find((r) => r.verdict === 'block' && r.app?.toLowerCase() === app.path?.toLowerCase() && r.app);

  async function load() {
    try {
      now = await api.apps();
      count = now.new.length;
    } catch (thrown) {
      error = sentence(thrown);
    }
  }

  onMount(async () => {
    await load();
    try {
      protection = await api.protection();
    } catch (thrown) {
      error ||= sentence(thrown);
    }
  });

  const keyOf = (app: App) => app.path ?? app.name;

  async function run(app: App, job: () => Promise<Protection | void>) {
    busy = true;
    error = '';
    failed = undefined;
    try {
      protection = (await job()) ?? protection;
      await load();
    } catch (thrown) {
      failed = { app: keyOf(app), text: sentence(thrown) };
    }
    busy = false;
  }

  async function unblock(app: App) {
    const key = rule(app)?.key;
    if (key) return api.unblock(key);
  }

  async function lookUp(app: App) {
    failed = undefined;
    for (const { address } of app.connections.slice(0, 20)) {
      if (names[address]) continue;
      try {
        names[address] = (await api.nameOf(address)) ?? 'has no name';
      } catch (thrown) {
        failed = { app: keyOf(app), text: sentence(thrown) };
        return;
      }
    }
  }
</script>

{#if error}<Note status="attention">{error}</Note>{/if}
{#if protection && !protection.ready}
  <Note status="info">The Hüter service isn't running, so apps can't be blocked now. Installing Hüter again puts it back.</Note>
{/if}

<Card title="Apps that use the network now">
  {#snippet aside()}<Button kind="quiet" icon="updates" onclick={load}>Look again</Button>{/snippet}
  <p>
    Blocking uses Windows' own firewall. The app stays installed, and you can unblock it at any time. Hüter tells you soon after an app
    uses the network for the first time; its first connection has already been made by then.
  </p>
  {#if now}
    <ul>
      {#each apps as app (keyOf(app))}
        <li>
          <div class="head">
            <span class="about">
              <strong>{app.name}</strong>
              {#if isNew(app)}<Pill kind="info">First time</Pill>{/if}
              {#if rule(app)}<Pill>Blocked</Pill>{/if}
              {#if app.path}<span class="small">{app.path}</span>{/if}
            </span>
            {#if app.path && isNew(app)}
              <Button disabled={busy} aria-label="Keep {app.name}" onclick={() => run(app, () => api.acceptApp(app.path ?? ''))}>Keep</Button>
            {/if}
            {#if rule(app)}
              <Button disabled={busy} aria-label="Unblock {app.name}" onclick={() => run(app, () => unblock(app))}>Unblock</Button>
            {:else if app.path}
              <Button
                disabled={busy || !protection?.ready}
                aria-label="Block {app.name}"
                onclick={() => run(app, () => api.block({ kind: 'app', path: app.path ?? '' }))}>Block</Button
              >
            {/if}
          </div>
          <details ontoggle={(event) => event.currentTarget.open && lookUp(app)}>
            <summary>{app.connections.length === 1 ? '1 place' : `${app.connections.length} places`}</summary>
            <ul class="places">
              {#each app.connections as place (`${place.address} ${place.port}`)}
                <li>
                  {place.address}, port {place.port}{place.count > 1 ? `, ${place.count} times` : ''} ·
                  {place.at_home ? 'in your home' : place.country ? country(place.country) : 'country not known'}
                  {#if names[place.address]}· {names[place.address]}{/if}
                </li>
              {/each}
            </ul>
          </details>
          {#if failed?.app === keyOf(app)}<div {@attach reveal}><Note status="attention">{failed.text}</Note></div>{/if}
        </li>
      {:else}
        <li>No app is connected right now.</li>
      {/each}
    </ul>
    <p class="small">The country is where the address is registered, which isn't always where the computer stands.</p>
  {:else if !error}
    <p role="status">Looking…</p>
  {/if}
</Card>

<style>
  p {
    color: var(--hu-text-2);
  }

  ul {
    display: grid;
    gap: var(--hu-space-3);
  }

  li {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  ul:not(.places) > li {
    padding-bottom: var(--hu-space-3);
    border-bottom: 1px solid var(--hu-border);
  }

  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-3);
  }

  .about {
    flex: 1 1 260px;
    min-width: 0;
  }

  .small,
  .places {
    display: block;
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }

  summary {
    padding: 6px 0;
    color: var(--hu-text-2);
    font-size: var(--hu-size-14);
    cursor: pointer;
  }
</style>
