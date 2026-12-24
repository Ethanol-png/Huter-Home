<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { Button, Pill } from '@huter/design-system';

  import type { Notes } from '../../lib/bindings/network/Notes';
  import type { Device } from '../../lib/bindings/network/Device';
  import { reveal } from '../../lib/reveal';
  import Card from '../drive/Card.svelte';
  import Field from '../drive/Field.svelte';
  import Note from '../drive/Note.svelte';
  import type { DeviceChange, Devices, NetworkApi } from './api';
  import HomeMap from './HomeMap.svelte';
  import { KINDS, linkSpeed, nameOf, sentence, when } from './words';

  interface Props {
    api: NetworkApi;
    /** How many devices are new. */
    count: number;
  }

  let { api, count = $bindable() }: Props = $props();

  let home = $state.raw<Devices>();
  let looking = $state(false);
  let error = $state('');
  let picked = $state<string>();
  let name = $state('');
  let notes = $state.raw<Notes>();
  let checking = $state(false);
  /** What went wrong with a button further down, shown beside it. */
  let flawsError = $state('');
  let changeError = $state('');

  async function checkFlaws() {
    checking = true;
    flawsError = '';
    try {
      notes = await api.flaws();
    } catch (thrown) {
      flawsError = sentence(thrown);
    }
    checking = false;
  }

  const named = (mac: string) => {
    const found = home?.devices.find((d) => d.mac === mac);
    return found ? nameOf(found) : mac;
  };

  const device = $derived(home?.devices.find((d) => d.mac === picked));

  async function load(look: boolean) {
    looking = look;
    error = '';
    try {
      home = await api.devices(look);
      count = home.devices.filter((d) => d.new).length;
    } catch (thrown) {
      error = sentence(thrown);
    }
    looking = false;
  }

  onMount(async () => {
    await load(false);
    if (!error) await load(true);
  });

  async function pick(mac: string) {
    picked = mac;
    changeError = '';
    name = home?.devices.find((d) => d.mac === mac)?.own_name ?? '';
    await tick();
    document.getElementById('network-device')?.scrollIntoView({ block: 'nearest' });
  }

  async function change(device: Device, what: DeviceChange) {
    changeError = '';
    try {
      await api.changeDevice(device.mac, what);
      await load(false);
    } catch (thrown) {
      changeError = sentence(thrown);
    }
  }
</script>

{#if error}<Note status="attention">{error}</Note>{/if}

<Card title="Your network">
  {#snippet aside()}
    <Button icon="scan-quick" disabled={looking} onclick={() => load(true)}>{looking ? 'Looking…' : 'Look again'}</Button>
  {/snippet}
  {#if home?.devices.length}
    <p role="status">
      {home.devices.filter((d) => d.online).length} devices are here now. This PC is on {home.wifi ? 'Wi-Fi' : 'a cable'}{home.link_speed
        ? `, linked at ${linkSpeed(home.link_speed)}`
        : ''}.
    </p>
    <HomeMap devices={home.devices} router={home.router} onpick={pick} />
  {:else if !error}
    <p role="status">Looking for devices. This takes a few seconds…</p>
  {/if}
  <p class="small">
    Some devices sleep and don't answer. Guest Wi-Fi and devices behind a second router can't be seen from this PC.
  </p>
</Card>

<Card title="Known flaws">
  <p>
    Compare your devices with the US cyber security agency's free list of flaws that attackers have used. Hüter downloads the list and
    compares it here, so nothing about your devices is sent.
  </p>
  <div><Button disabled={checking} onclick={checkFlaws}>{checking ? 'Checking…' : 'Check for known flaws'}</Button></div>
  {#if flawsError}<div {@attach reveal}><Note status="attention">{flawsError}</Note></div>{/if}
  {#if notes}
    {#if notes.devices.length}
      <p role="status" {@attach reveal}>
        Flaws are listed for {notes.devices.length === 1 ? 'one of your devices' : `${notes.devices.length} of your devices`}. This doesn't mean
        a device is open to them: Hüter can't see which software it runs. Open the maker's app or the device's settings page and install the
        newest update. A device that gets no updates any more is worth replacing.
      </p>
      <ul class="flaws">
        {#each notes.devices as found (found.mac)}
          <li>
            <strong>{named(found.mac)}</strong>:
            {found.total} known {found.total === 1 ? 'flaw' : 'flaws'} for this {found.same_model ? 'model' : "maker's products"}.
            <ul>
              {#each found.flaws as flaw (flaw.cve)}
                <li>{flaw.name} ({flaw.cve}, listed {flaw.added}){flaw.ransomware ? '. Used by ransomware.' : ''}</li>
              {/each}
            </ul>
          </li>
        {/each}
      </ul>
    {:else}
      <p role="status" {@attach reveal}>
        Nothing on the list matches the makers and models Hüter could recognise. That doesn't prove your devices are safe, so keep them up to
        date.
      </p>
    {/if}
    <p class="small">List from {notes.released}.</p>
  {/if}
</Card>

{#if device}
  <div id="network-device">
    <Card title={nameOf(device)}>
      {#snippet aside()}{#if device.new}<Pill kind="info">New</Pill>{/if}{/snippet}
      {#if device.new}
        <p>
          This device wasn't here before. It may be a visitor's phone or something you just bought. If nobody at home knows it, change
          your Wi-Fi password.
        </p>
      {/if}
      <dl>
        <dt>Kind</dt>
        <dd>{KINDS[device.kind]}</dd>
        {#if device.maker}<dt>Maker</dt><dd>{device.maker}</dd>{/if}
        {#if device.model}<dt>Model</dt><dd>{device.model}</dd>{/if}
        <dt>Address</dt>
        <dd>{device.addresses.join(', ')}</dd>
        <dt>Hardware address</dt>
        <dd>{device.mac}{device.made_up_address ? ' (made up by the device, for privacy)' : ''}</dd>
        <dt>First seen</dt>
        <dd>{when(device.first_seen)}</dd>
        <dt>Last seen</dt>
        <dd>{when(device.last_seen)}</dd>
      </dl>
      <form
        onsubmit={(event) => {
          event.preventDefault();
          void change(device, { kind: 'rename', name });
        }}
      >
        <Field label="Your name for it" bind:value={name} maxlength={80} hint="Only Hüter uses this name." />
        <div class="buttons">
          <Button type="submit">Save the name</Button>
          {#if device.new}<Button kind="primary" onclick={() => change(device, { kind: 'accept' })}>I know this device</Button>{/if}
          {#if !device.this_pc}<Button kind="quiet" onclick={() => change(device, { kind: 'forget' })}>Take it off the list</Button>{/if}
        </div>
        {#if changeError}<div {@attach reveal}><Note status="attention">{changeError}</Note></div>{/if}
      </form>
    </Card>
  </div>
{/if}

<style>
  p {
    color: var(--hu-text-2);
  }

  .flaws {
    display: grid;
    gap: var(--hu-space-3);
    overflow-wrap: anywhere;
  }

  .small {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }

  dl {
    display: grid;
    grid-template-columns: max-content minmax(0, 1fr);
    gap: 6px var(--hu-space-5);
  }

  dt {
    color: var(--hu-text-3);
  }

  dd {
    overflow-wrap: anywhere;
  }

  form {
    display: grid;
    gap: var(--hu-space-4);
    max-width: 480px;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-4);
  }
</style>
