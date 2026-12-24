<script lang="ts">
  import { Button } from '@huter/design-system';
  import { onMount } from 'svelte';

  import type { Router } from '../../lib/bindings/router/Router';
  import { dashboard } from '../../lib/dashboard.svelte';
  import { href, route } from '../../lib/route.svelte';
  import Card from '../drive/Card.svelte';
  import Note from '../drive/Note.svelte';
  import { problem, routerApi, type RouterApi } from './api';
  import Away from './Away.svelte';
  import Devices from './Devices.svelte';
  import Find from './Find.svelte';
  import Network from './Network.svelte';
  import Ports from './Ports.svelte';
  import Spots from './Spots.svelte';
  import type { Act } from './types';
  import Updates from './Updates.svelte';

  const PARTS = [
    { id: '', title: 'Weak spots' },
    { id: 'wifi', title: 'Wi-Fi and filtering' },
    { id: 'devices', title: 'Devices' },
    { id: 'away', title: 'Away from home' },
    { id: 'updates', title: 'Updates and undo' },
    { id: 'ports', title: 'Open ports' },
  ] as const;

  let api = $state.raw<RouterApi>();
  let router = $state.raw<Router>();
  let error = $state('');
  let busy = $state(false);

  const part = $derived(PARTS.find((p) => p.id === route.part)?.id ?? '');

  const act: Act = async (work) => {
    busy = true;
    error = '';
    try {
      router = await work();
      void dashboard.refresh();
      return undefined;
    } catch (thrown) {
      return problem(thrown).text;
    } finally {
      busy = false;
    }
  };

  async function forget() {
    error = (await act(() => api!.forget())) ?? '';
  }

  async function look() {
    const now = api;
    if (!now) return;
    busy = true;
    error = '';
    try {
      router = await now.overview();
    } catch (thrown) {
      error = problem(thrown).text;
    } finally {
      busy = false;
    }
  }

  onMount(() => {
    void routerApi().then((ready) => {
      api = ready;
      return look();
    });
  });
</script>

<div class="page">
  {#if error}<Note status="attention">{error}</Note>{/if}

  {#if !api || !router}
    {#if !error}<p role="status">Looking for your router…</p>{/if}
  {:else if router.at === 'none'}
    <Find {api} canSetUp={router.can_set_up} {busy} {act} />
  {:else if router.at === 'away'}
    <Note status="attention">{router.why.text}</Note>
    <Card title="Can't reach your router">
      <p>Hüter knows a router at {router.address}. Connect this PC to your home network and try again.</p>
      <div class="buttons">
        <Button kind="primary" disabled={busy} onclick={look}>Try again</Button>
        <Button disabled={busy} onclick={forget}>Forget this router</Button>
      </div>
    </Card>
  {:else}
    {#if router.went_back}
      <Note status="attention">The router took the last change back, because this PC could no longer reach it.</Note>
    {/if}
    {#if router.pending}
      <Note status="info">A change is waiting. The router undoes it by itself if nobody confirms it.</Note>
    {/if}
    <header>
      <div>
        <h2>{router.model}</h2>
        <p>OpenWrt {router.version} at {router.address}{router.internet ? '' : ', no internet right now'}</p>
      </div>
      <Button kind="quiet" icon="updates" disabled={busy} onclick={look}>Look again</Button>
    </header>

    <nav aria-label="Router">
      <ul>
        {#each PARTS as { id, title } (id)}
          <li><a href={href('router', id)} aria-current={id === part ? 'page' : undefined}>{title}</a></li>
        {/each}
      </ul>
    </nav>

    {#if part === 'wifi'}
      <Network {api} here={router} {busy} {act} />
    {:else if part === 'devices'}
      <Devices {api} />
    {:else if part === 'away'}
      <Away {api} here={router} {busy} {act} />
    {:else if part === 'updates'}
      <Updates {api} here={router} {busy} {act} />
    {:else if part === 'ports'}
      <Ports {api} />
    {:else}
      <Spots {api} here={router} {busy} {act} />
    {/if}
  {/if}
</div>

<style>
  .page {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--hu-space-4);
    max-width: 960px;
  }

  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--hu-space-3);
  }

  h2 {
    font: 700 1.25rem / 1.3 var(--hu-font-display);
    overflow-wrap: anywhere;
  }

  p {
    color: var(--hu-text-2);
  }

  nav {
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

  nav a[aria-current] {
    border-color: var(--hu-accent);
    color: var(--hu-text);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-3);
  }
</style>
