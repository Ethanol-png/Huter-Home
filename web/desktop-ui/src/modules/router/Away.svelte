<!-- The home VPN. -->
<script lang="ts">
  import { Button } from '@huter/design-system';

  import type { Here } from '../../lib/bindings/router/Here';
  import { reveal } from '../../lib/reveal';
  import Card from '../drive/Card.svelte';
  import Field from '../drive/Field.svelte';
  import Note from '../drive/Note.svelte';
  import { problem, type RouterApi } from './api';
  import Ask from './Ask.svelte';
  import Check from './Check.svelte';
  import type { Act } from './types';

  interface Props {
    api: RouterApi;
    here: Here;
    busy: boolean;
    act: Act;
  }

  let { api, here, busy, act }: Props = $props();

  let name = $state('');
  let host = $state('');
  let everything = $state(false);
  let qr = $state('');
  let added = $state('');
  /** What went wrong, and at which button: a device's address, or one of the names below. */
  let failed = $state.raw<{ at: string; text: string }>();
  let password = $state('');
  let installing = $state(false);

  async function setUp(event: SubmitEvent) {
    event.preventDefault();
    installing = true;
    failed = undefined;
    const text = await act(async () => {
      const router = await api.vpnSetup(password);
      password = '';
      return router;
    });
    if (text) failed = { at: 'install', text };
    installing = false;
  }

  async function add(event: SubmitEvent) {
    event.preventDefault();
    failed = undefined;
    const text = await act(async () => {
      const result = await api.vpnAdd(name, host, everything);
      qr = result.qr_svg;
      added = name;
      name = '';
      return result.router;
    });
    if (text) failed = { at: 'add', text };
  }

  async function remove(address: string) {
    failed = undefined;
    const text = await act(() => api.vpnRemove(address));
    if (text) failed = { at: address, text };
  }

  async function done(save: boolean) {
    failed = undefined;
    try {
      await api.vpnSave(save);
      if (!save) qr = '';
    } catch (thrown) {
      failed = { at: 'code', text: problem(thrown).text };
    }
  }
</script>

{#snippet wentWrong(at: string)}
  {#if failed?.at === at}<div class="wrong" {@attach reveal}><Note status="attention">{failed.text}</Note></div>{/if}
{/snippet}

{#if here.vpn.can === 'no-wireguard'}
  <Card title="Set up the home VPN">
    <p>
      Your router needs one more piece of software, WireGuard. It downloads it from OpenWrt's own server, checks it and
      installs it. The network at home stops for about a minute at the end.
    </p>
    {#if here.vpn.devices.length}
      <Note status="attention">
        WireGuard is gone, as it is after a router update. Your devices can get in again once it is installed.
      </Note>
    {/if}
    {#if installing}<Note status="info">Installing WireGuard. This takes a few minutes at most.</Note>{/if}
    <form onsubmit={setUp}>
      <Field
        label="The router's main password"
        secret
        autocomplete="current-password"
        bind:value={password}
        hint="This PC's own login may not install software."
      />
      <div><Button type="submit" kind="primary" disabled={busy || !password}>Install WireGuard</Button></div>
      {@render wentWrong('install')}
    </form>
  </Card>
{:else}
  {#if here.vpn.can === 'not-reachable'}
    <Note status="attention">
      Your router has no public internet address, probably because your provider shares one between several homes or
      there is another router in front of it. Devices away from home can't reach it unless that changes.
    </Note>
  {/if}

  {#if qr}
    <!-- The code is asked for further down the screen, so it is brought into view. -->
    {#key qr}
      <div {@attach reveal}>
        <Card title="Scan this with {added}">
          <img src="data:image/svg+xml,{encodeURIComponent(qr)}" alt="QR code with the VPN settings for {added}" />
          <p>
            In the WireGuard app on the other device, add a tunnel and scan the code. The code holds that device's private
            key, so don't show it to anyone. Hüter doesn't keep it.
          </p>
          <div class="buttons">
            <Button onclick={() => done(true)}>Save it as a file instead</Button>
            <Button kind="primary" onclick={() => done(false)}>I've added it</Button>
          </div>
          {@render wentWrong('code')}
        </Card>
      </div>
    {/key}
  {/if}

  <Card title="Devices that can connect from outside">
    <ul class="list">
      {#each here.vpn.devices as device (device.address)}
        <li>
          <span><strong>{device.name}</strong> <span class="quiet">{device.address}</span></span>
          <Ask
            action="Remove"
            warning="{device.name} can't connect any more. Its settings stop working."
            confirm="Remove {device.name}"
            disabled={busy}
            onconfirm={() => remove(device.address)}
          />
          {@render wentWrong(device.address)}
        </li>
      {:else}
        <li>No device yet.</li>
      {/each}
    </ul>
  </Card>

  <Card title="Add a phone or laptop">
    <form onsubmit={add}>
      <Field label="Name of the device" bind:value={name} maxlength={30} />
      <Field
        label="Your home's internet address"
        bind:value={host}
        hint="Leave empty to use the address your router has now. A changing address needs a dynamic DNS name."
      />
      <Check label="Send all of its traffic through home, not only traffic for home" bind:checked={everything} />
      <div><Button type="submit" kind="primary" disabled={busy || !name.trim()}>Add it and show the code</Button></div>
      {@render wentWrong('add')}
    </form>
  </Card>
{/if}

<style>
  form {
    display: grid;
    gap: var(--hu-space-4);
  }

  p,
  .quiet {
    color: var(--hu-text-2);
    font-size: var(--hu-size-14);
  }

  .wrong {
    flex-basis: 100%;
  }

  img {
    width: min(100%, 320px);
    background: #fff;
    padding: var(--hu-space-3);
    border-radius: var(--hu-radius-control);
  }

  .list {
    display: grid;
    gap: var(--hu-space-3);
  }

  .list li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--hu-space-3);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-3);
  }
</style>
