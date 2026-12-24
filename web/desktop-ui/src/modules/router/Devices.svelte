<script lang="ts">
  import { Button, Pill } from '@huter/design-system';
  import { onMount } from 'svelte';

  import type { DeviceChange } from '../../lib/bindings/router/DeviceChange';
  import type { HomeDevice } from '../../lib/bindings/router/HomeDevice';
  import { reveal } from '../../lib/reveal';
  import Card from '../drive/Card.svelte';
  import Field from '../drive/Field.svelte';
  import Note from '../drive/Note.svelte';
  import { problem, type RouterApi } from './api';
  import { DAYS } from './words';

  interface Props {
    api: RouterApi;
  }

  let { api }: Props = $props();

  let devices = $state.raw<HomeDevice[] | null>(null);
  let error = $state('');
  /** What went wrong with a change to one device, shown with it. */
  let failed = $state.raw<{ mac: string; text: string }>();
  let busy = $state(false);
  /** The device whose details are open. */
  let open = $state('');
  let name = $state('');
  let from = $state('21:00');
  let to = $state('07:00');
  let days = $state<string[]>([]);

  const nameOf = (device: HomeDevice) => device.name ?? device.host ?? device.mac;
  const ZONES: Record<string, string> = { home: 'Home', guest: 'Guest', smart: 'Smart devices' };

  async function load() {
    try {
      devices = await api.devices();
    } catch (thrown) {
      error = problem(thrown).text;
    }
  }

  async function change(wanted: DeviceChange) {
    busy = true;
    failed = undefined;
    try {
      devices = await api.deviceChange(wanted);
    } catch (thrown) {
      failed = { mac: wanted.mac, text: problem(thrown).text };
    } finally {
      busy = false;
    }
  }

  function show(device: HomeDevice) {
    if (open === device.mac) {
      open = '';
      return;
    }
    open = device.mac;
    name = device.name ?? '';
    from = device.bedtime?.from ?? '21:00';
    to = device.bedtime?.to ?? '07:00';
    days = device.bedtime?.days ?? DAYS.map((d) => d.id);
  }

  onMount(load);
</script>

{#if error}<Note status="attention">{error}</Note>{/if}

{#if devices}
  <Card title="Devices at home">
    <ul class="devices">
      {#each devices as device (device.mac)}
        <li>
          <div class="line">
            <div class="about">
              <strong>{nameOf(device)}</strong>
              <span>{device.ip ?? 'Not connected'} · {ZONES[device.zone] ?? device.zone}{device.online ? '' : ' · Offline'}</span>
            </div>
            {#if !device.known}<Pill kind="accent">New</Pill>{/if}
            {#if device.paused}<Pill kind="danger">Paused</Pill>{/if}
            {#if device.bedtime}<Pill>Bedtime {device.bedtime.from}–{device.bedtime.to}</Pill>{/if}
            {#if !device.known}
              <Button disabled={busy} onclick={() => change({ mac: device.mac, known: true })} aria-label="It's mine: {nameOf(device)}">
                It's mine
              </Button>
            {/if}
            <Button
              disabled={busy}
              onclick={() => change({ mac: device.mac, paused: !device.paused_by_hand })}
              aria-label="{device.paused_by_hand ? 'Resume' : 'Pause'} {nameOf(device)}"
            >
              {device.paused_by_hand ? 'Resume' : 'Pause'}
            </Button>
            <Button kind="quiet" onclick={() => show(device)} aria-expanded={open === device.mac} aria-label="Details of {nameOf(device)}">
              Details
            </Button>
          </div>
          {#if open === device.mac}
            <div class="details" {@attach reveal}>
              <p>Hardware address {device.mac}{device.private_address ? '. This device uses a private address that can change.' : '.'}</p>
              <div class="row">
                <Field label="Name" bind:value={name} />
                <Button disabled={busy} onclick={() => change({ mac: device.mac, name: name.trim() })}>Save the name</Button>
              </div>
              <fieldset>
                <legend>Bedtime: no internet at night</legend>
                <label>From <input type="time" bind:value={from} /></label>
                <label>To <input type="time" bind:value={to} /></label>
                <div class="days">
                  {#each DAYS as day (day.id)}
                    <label>
                      <input type="checkbox" checked={days.includes(day.id)} onchange={(e) => (days = e.currentTarget.checked ? [...days, day.id] : days.filter((d) => d !== day.id))} />
                      {day.name}
                    </label>
                  {/each}
                </div>
                <div class="days">
                  <Button
                    disabled={busy || days.length === 0 || !from || !to || from === to}
                    onclick={() => change({ mac: device.mac, bedtime: { set: { from, to, days: DAYS.map((d) => d.id).filter((d) => days.includes(d)) } } })}
                  >
                    Save bedtime
                  </Button>
                  {#if device.bedtime}
                    <Button disabled={busy} onclick={() => change({ mac: device.mac, bedtime: 'off' })}>Remove bedtime</Button>
                  {/if}
                </div>
              </fieldset>
            </div>
          {/if}
          {#if failed?.mac === device.mac}
            <div class="wrong" {@attach reveal}><Note status="attention">{failed.text}</Note></div>
          {/if}
        </li>
      {:else}
        <li>The router hasn't seen any devices yet.</li>
      {/each}
    </ul>
    <p>Pausing and bedtime work at once, and only for that device.</p>
  </Card>
{:else if !error}
  <p role="status">Asking the router…</p>
{/if}

<style>
  .devices {
    display: grid;
    gap: var(--hu-space-3);
  }

  .devices > li {
    padding: var(--hu-space-3) var(--hu-space-4);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-control);
    background: var(--hu-panel);
  }

  .line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-3);
  }

  .wrong {
    margin-top: var(--hu-space-3);
  }

  .about {
    display: grid;
    flex: 1 1 200px;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .about span,
  p {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }

  .details {
    display: grid;
    gap: var(--hu-space-3);
    margin-top: var(--hu-space-3);
    padding-top: var(--hu-space-3);
    border-top: 1px solid var(--hu-border);
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: var(--hu-space-3);
  }

  fieldset {
    display: grid;
    justify-items: start;
    gap: var(--hu-space-3);
    border: 0;
    padding: 0;
  }

  legend {
    margin-bottom: var(--hu-space-2);
    font-weight: 600;
    font-size: var(--hu-size-14);
  }

  label {
    display: flex;
    align-items: center;
    gap: var(--hu-space-2);
  }

  input[type='time'] {
    min-height: 36px;
    padding: 0 var(--hu-space-3);
    border: 1.5px solid var(--hu-border-strong);
    border-radius: var(--hu-radius-control);
    background: var(--hu-panel);
    color: inherit;
  }

  .days {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-3);
  }
</style>
