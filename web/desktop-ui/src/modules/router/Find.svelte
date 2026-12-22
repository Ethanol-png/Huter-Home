<!-- Connects a router, or shows what Hüter can do for other routers. -->
<script lang="ts">
  import { Button } from '@huter/design-system';

  import type { FirstImage } from '../../lib/bindings/router/FirstImage';
  import type { Seen } from '../../lib/bindings/router/Seen';
  import Card from '../drive/Card.svelte';
  import Field from '../drive/Field.svelte';
  import Note from '../drive/Note.svelte';
  import { problem, type RouterApi } from './api';
  import Ports from './Ports.svelte';
  import type { Act } from './types';

  interface Props {
    api: RouterApi;
    canSetUp: boolean;
    busy: boolean;
    act: Act;
  }

  let { api, canSetUp, busy, act }: Props = $props();

  let address = $state('192.168.1.1');
  let seen = $state.raw<Seen | null>(null);
  let first = $state('');
  let second = $state('');
  let label = $state('');
  let image = $state.raw<FirstImage | null>(null);
  let downloaded = $state(0);
  let saved = $state(false);
  let error = $state('');
  let looking = $state(false);

  async function run(work: () => Promise<void>) {
    looking = true;
    error = '';
    try {
      await work();
    } catch (thrown) {
      error = problem(thrown).text;
    } finally {
      looking = false;
    }
  }

  const look = (event: SubmitEvent) => {
    event.preventDefault();
    seen = null;
    first = second = '';
    void run(async () => void (seen = await api.look(address.trim())));
  };

  const setUp = (event: SubmitEvent) => {
    event.preventDefault();
    if (seen?.is !== 'fresh' && seen?.is !== 'locked') return;
    const { fingerprint } = seen;
    const fresh = seen.is === 'fresh';
    void act(() => api.setUp(address.trim(), fingerprint, fresh ? '' : first, fresh ? first : ''));
  };

  const find = (event: SubmitEvent) => {
    event.preventDefault();
    image = null;
    saved = false;
    downloaded = 0;
    void run(async () => void (image = await api.firstFind(label.trim(), (bytes) => (downloaded = bytes))));
  };

  const mismatch = $derived(second !== '' && first !== second);
</script>

<Card title="Connect your router">
  <p>Hüter Router works with routers that run OpenWrt. Look for yours on the network.</p>
  <form onsubmit={look}>
    <Field label="Router address" bind:value={address} hint="Often 192.168.1.1. It is printed on the router." />
    <div><Button type="submit" kind="primary" disabled={looking || !address.trim()}>Look</Button></div>
  </form>
  {#if error}<Note status="attention">{error}</Note>{/if}

  {#if seen?.is === 'fresh'}
    <Note status="good">A new {seen.model} with OpenWrt {seen.version}. It has no password yet.</Note>
    {#if canSetUp}
      <form onsubmit={setUp}>
        <Field label="Choose a password for your router" secret autocomplete="new-password" bind:value={first} hint="12 characters or more. Write it down." />
        <Field
          label="Password again"
          secret
          autocomplete="new-password"
          bind:value={second}
          {...mismatch ? { error: "These two don't match yet." } : {}}
        />
        <div><Button type="submit" kind="primary" disabled={busy || first.length < 12 || first !== second}>Set up this router</Button></div>
      </form>
    {:else}
      <Note status="info">This build of Hüter Home can't set up a new router.</Note>
    {/if}
  {:else if seen?.is === 'locked'}
    <Note status="info">There is a router with a password here. Type its password to connect this PC.</Note>
    {#if canSetUp}
      <form onsubmit={setUp}>
        <Field label="The router's password" secret autocomplete="current-password" bind:value={first} />
        <div><Button type="submit" kind="primary" disabled={busy || !first}>Connect</Button></div>
      </form>
    {:else}
      <Note status="info">This build of Hüter Home can't set up a router.</Note>
    {/if}
  {:else if seen?.is === 'other'}
    <Note status="info">That router runs other software. You can still check its open ports below.</Note>
  {:else if seen?.is === 'nobody'}
    <Note status="attention">Nothing answers at that address. Check that this PC is connected to the router.</Note>
  {/if}
</Card>

<Card title="A router with its maker's software">
  <p>
    If OpenWrt supports your model, Hüter downloads it and checks it. You then install it from the router's own page. A
    wrong file can permanently break a router, so type the model exactly as printed on the label, with its hardware
    version.
  </p>
  <form onsubmit={find}>
    <Field label="Model and hardware version" bind:value={label} hint="For example: TP-Link Archer AX23 v1" />
    <div><Button type="submit" disabled={looking || !label.trim()}>Find OpenWrt for it</Button></div>
  </form>
  {#if looking && downloaded}<p role="status">Downloading: {Math.round(downloaded / 1_000_000)} MB</p>{/if}
  {#if image}
    <Note status="good">OpenWrt {image.version} for {image.model} is checked: {image.file}</Note>
    <div>
      <Button kind="primary" disabled={looking} onclick={() => run(async () => void (saved = await api.firstSave()))}>
        Save the file
      </Button>
    </div>
    {#if saved}
      <ol>
        <li>Log in to your router's own page and find "Firmware update".</li>
        <li>Choose the file you saved and start the update. Don't unplug the router.</li>
        <li>After a few minutes the router is at 192.168.1.1. Connect this PC with a cable.</li>
        <li>Come back here and press Look.</li>
      </ol>
    {/if}
  {/if}
</Card>

<Ports {api} others />

<style>
  form {
    display: grid;
    gap: var(--hu-space-4);
  }

  p {
    color: var(--hu-text-2);
  }

  ol {
    list-style: decimal;
    padding-left: var(--hu-space-5);
    display: grid;
    gap: var(--hu-space-2);
  }
</style>
