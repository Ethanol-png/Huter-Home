<script lang="ts">
  import { onMount } from 'svelte';
  import { Button, Pill, StatusIcon } from '@huter/design-system';

  import type { DeviceDoor } from '../../lib/bindings/network/DeviceDoor';
  import type { View } from '../../lib/bindings/network/View';
  import { reveal } from '../../lib/reveal';
  import Card from '../drive/Card.svelte';
  import Note from '../drive/Note.svelte';
  import type { Devices, Doors, NetworkApi } from './api';
  import { USES, country, nameOf, sentence } from './words';

  let { api }: { api: NetworkApi } = $props();

  let doors = $state.raw<Doors>();
  let others = $state.raw<{ found: DeviceDoor[]; home: Devices }>();
  let view = $state.raw<View>();
  let busy = $state<'devices' | 'internet'>();
  let error = $state('');
  /** What went wrong with a button further down, shown beside it. */
  let failed = $state.raw<{ at: 'devices' | 'internet'; text: string }>();

  onMount(async () => {
    try {
      doors = await api.doors();
    } catch (thrown) {
      error = sentence(thrown);
    }
  });

  async function run(what: 'devices' | 'internet') {
    busy = what;
    failed = undefined;
    try {
      if (what === 'internet') view = await api.internet();
      else others = { found: await api.deviceDoors(), home: await api.devices(false) };
    } catch (thrown) {
      failed = { at: what, text: sentence(thrown) };
    }
    busy = undefined;
  }

  const owner = (mac: string) => {
    const device = others?.home.devices.find((d) => d.mac === mac);
    return device ? nameOf(device) : mac;
  };
</script>

{#if error}<Note status="attention">{error}</Note>{/if}

<Card title="On this PC">
  <p>These programs wait for other devices to connect. An open door isn't a problem by itself.</p>
  {#if doors}
    <ul class="list">
      {#each doors.doors as door (`${door.port} ${door.app}`)}
        <li>
          <StatusIcon status={door.risky ? 'attention' : 'info'} />
          <span>
            <strong>{USES[door.used_for].name}</strong> · port {door.port} · {door.app}
            <span class="small">
              {USES[door.used_for].means}
              {#if door.reachable === true}Windows' firewall lets others through to it on this network.{:else if door.reachable === false}Windows'
                firewall keeps others out.{/if}
            </span>
          </span>
        </li>
      {:else}
        <li>No program waits for connections.</li>
      {/each}
    </ul>
    <p>
      {#if doors.shares === null}The shared folders couldn't be read.
      {:else if doors.shares.length}Shared folders: {doors.shares.map((s) => s.name).join(', ')}.
      {:else}This PC shares no folders.{/if}
    </p>
  {:else if !error}
    <p role="status">Looking…</p>
  {/if}
</Card>

<Card title="On other devices at home">
  <p>Hüter knocks on 18 well-known doors of each device to see which ones open. It doesn't sign in or try passwords.</p>
  <div><Button disabled={busy !== undefined} onclick={() => run('devices')}>{busy === 'devices' ? 'Checking…' : 'Check the devices'}</Button></div>
  {#if failed?.at === 'devices'}<div {@attach reveal}><Note status="attention">{failed.text}</Note></div>{/if}
  {#if others}
    <ul class="list" aria-label="Open doors on other devices" {@attach reveal}>
      {#each others.found as door (`${door.mac} ${door.port}`)}
        <li>
          <StatusIcon status={door.risky ? 'attention' : 'info'} />
          <span>
            <strong>{owner(door.mac)}</strong> · {USES[door.used_for].name} · port {door.port}
            <span class="small">
              {USES[door.used_for].means}
              {#if door.risky}Look in the device's settings or manual for how to switch it off, or update the device.{/if}
            </span>
          </span>
          {#if door.risky}<Pill>Worth closing</Pill>{/if}
        </li>
      {:else}
        <li>No well-known door opened.</li>
      {/each}
    </ul>
  {/if}
</Card>

<Card title="What the internet sees">
  <p>
    Asks Cloudflare for your home's public address, then asks Shodan, a public scanner, which open doors it has seen there. Both get to
    know your address. Nothing else is sent.
  </p>
  <div>
    <Button disabled={busy !== undefined} onclick={() => run('internet')}>{busy === 'internet' ? 'Asking…' : 'Yes, ask both'}</Button>
  </div>
  {#if failed?.at === 'internet'}<div {@attach reveal}><Note status="attention">{failed.text}</Note></div>{/if}
  {#if view}
    <div class="view" role="status" {@attach reveal}>
      <p><strong>{view.address}</strong>{view.country ? `, registered in ${country(view.country)}` : ''}</p>
      {#if view.ports.length}
        <p>
          Open doors the scanner has seen: {view.ports.join(', ')}. Its list is about a week old, and an address can have belonged to
          someone else before.
        </p>
      {:else}
        <p>The scanner knows of no open doors at this address.</p>
      {/if}
      {#if view.flaws.length}
        <p>It also lists these known flaws. It guesses them from version numbers, so check with your router's maker: {view.flaws.join(', ')}.</p>
      {/if}
    </div>
  {/if}
</Card>

<style>
  p {
    color: var(--hu-text-2);
    overflow-wrap: anywhere;
  }

  .list {
    display: grid;
    gap: var(--hu-space-3);
  }

  .list li {
    display: flex;
    align-items: flex-start;
    gap: var(--hu-space-3);
  }

  .list li > span {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .small {
    display: block;
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }

  .view {
    display: grid;
    gap: var(--hu-space-2);
  }
</style>
