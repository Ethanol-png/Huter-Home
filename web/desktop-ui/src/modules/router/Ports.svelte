<!-- Works with any router: what programs opened, and the status of a FRITZ!Box. -->
<script lang="ts">
  import { Button } from '@huter/design-system';

  import type { FritzboxStatus } from '../../lib/bindings/router/FritzboxStatus';
  import type { Ports } from '../../lib/bindings/router/Ports';
  import { reveal } from '../../lib/reveal';
  import Card from '../drive/Card.svelte';
  import Field from '../drive/Field.svelte';
  import Note from '../drive/Note.svelte';
  import { problem, type RouterApi } from './api';

  interface Props {
    api: RouterApi;
    /** Also offers the FRITZ!Box status, for people without Hüter Router. */
    others?: boolean;
  }

  let { api, others = false }: Props = $props();

  let ports = $state.raw<Ports | null>(null);
  let status = $state.raw<FritzboxStatus | null>(null);
  let address = $state('192.168.178.1');
  let user = $state('');
  let password = $state('');
  /** What went wrong, and at which button. */
  let failed = $state.raw<{ at: string; text: string }>();
  let busy = $state(false);

  async function run(at: string, work: () => Promise<void>) {
    busy = true;
    failed = undefined;
    try {
      await work();
    } catch (thrown) {
      failed = { at, text: problem(thrown).text };
    } finally {
      busy = false;
    }
  }

  const list = () => run('list', async () => void (ports = await api.ports()));

  const read = (event: SubmitEvent) => {
    event.preventDefault();
    void run('fritzbox', async () => {
      status = null;
      status = await api.fritzbox(address.trim(), user.trim(), password);
      password = '';
    });
  };

  const SECURITY = { none: 'No password', outdated: 'Outdated protection', good: 'Protected', unknown: "Couldn't tell" } as const;
  const yesNo = (value: boolean | null) => (value === null ? "Couldn't tell" : value ? 'Yes' : 'No');
</script>

{#snippet wentWrong(at: string)}
  {#if failed?.at === at}<div class="wrong" {@attach reveal}><Note status="attention">{failed.text}</Note></div>{/if}
{/snippet}

<Card title="Ports that programs opened">
  <p>Programs at home can ask the router to let the internet reach them (UPnP). See which ones did, and close what you don't need.</p>
  <div><Button disabled={busy} onclick={list}>Look for open ports</Button></div>
  {@render wentWrong('list')}
  {#if ports}
    {#if ports.routers.length === 0}
      <Note status="info">No router here opens ports on request.</Note>
    {/if}
    {#each ports.routers as router (router.address)}
      <h3>{router.name || router.address}</h3>
      <ul class="list">
        {#each router.open as port (`${port.protocol}${port.port}`)}
          <li>
            <span>
              <strong>{port.name || 'No name'}</strong>
              <span class="quiet">{port.protocol} port {port.port} leads to {port.device}:{port.device_port}</span>
            </span>
            <Button
              disabled={busy}
              onclick={() =>
                run(
                  `${router.address} ${port.protocol} ${port.port}`,
                  async () => void (ports = await api.portClose(router.address, port.port, port.protocol)),
                )}
              aria-label="Close {port.protocol} port {port.port}">Close</Button
            >
            {@render wentWrong(`${router.address} ${port.protocol} ${port.port}`)}
          </li>
        {:else}
          <li>Nothing is open.</li>
        {/each}
      </ul>
    {/each}
    {#if ports.closed.length}
      <h3>Closed here</h3>
      <ul class="list">
        {#each ports.closed as port (`${port.protocol}${port.port}`)}
          <li>
            <span>{port.name || 'No name'} <span class="quiet">{port.protocol} port {port.port}</span></span>
            <Button
              disabled={busy}
              onclick={() =>
                run(
                  `closed ${port.protocol} ${port.port}`,
                  async () => void (ports = await api.portReopen(port.port, port.protocol)),
                )}
              aria-label="Open again: {port.protocol} port {port.port}">Open again</Button
            >
            {@render wentWrong(`closed ${port.protocol} ${port.port}`)}
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</Card>

{#if others}
  <Card title="FRITZ!Box status">
    <p>Reads the Wi-Fi protection and updates of a FRITZ!Box. Nothing is changed, and the password isn't stored.</p>
    <form onsubmit={read}>
      <Field label="FRITZ!Box address" bind:value={address} />
      <Field label="User name" bind:value={user} autocomplete="username" />
      <Field label="Password of the FRITZ!Box" secret autocomplete="current-password" bind:value={password} />
      <div><Button type="submit" disabled={busy || !password}>Read status</Button></div>
      {@render wentWrong('fritzbox')}
    </form>
    {#if status}
      <dl {@attach reveal}>
        <dt>Model</dt>
        <dd>{status.model}{status.version ? `, software ${status.version}` : ''}</dd>
        <dt>Update waiting</dt>
        <dd>{yesNo(status.update_ready)}</dd>
        <dt>Router pages reachable from the internet</dt>
        <dd>{yesNo(status.open_to_internet)}</dd>
        <dt>Devices may open ports</dt>
        <dd>{yesNo(status.upnp)}</dd>
        {#each status.wifi as wifi (wifi.name)}
          <dt>Wi-Fi {wifi.name}</dt>
          <dd>{wifi.on ? SECURITY[wifi.security] : 'Off'}</dd>
        {/each}
      </dl>
    {/if}
  </Card>
{/if}

<style>
  form {
    display: grid;
    gap: var(--hu-space-4);
  }

  p {
    color: var(--hu-text-2);
  }

  h3 {
    font: 700 1rem / 1.35 var(--hu-font-display);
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
    overflow-wrap: anywhere;
  }

  .wrong {
    flex-basis: 100%;
  }

  .quiet {
    display: block;
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }

  dl {
    display: grid;
    grid-template-columns: minmax(0, max-content) minmax(0, 1fr);
    gap: var(--hu-space-2) var(--hu-space-4);
  }

  dt {
    font-weight: 600;
  }
</style>
