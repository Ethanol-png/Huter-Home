<!-- The home as a picture: the internet, the router, and the devices behind it. -->
<script lang="ts">
  import { Icon } from '@huter/design-system';

  import type { Device } from '../../lib/bindings/network/Device';
  import { KINDS, nameOf } from './words';

  interface Props {
    devices: readonly Device[];
    router: string | null;
    onpick: (mac: string) => void;
  }

  let { devices, router, onpick }: Props = $props();

  const gate = $derived(devices.find((d) => d.mac === router));
  const others = $derived(devices.filter((d) => d.mac !== router));
  const ICONS: Partial<Record<Device['kind'], string>> = {
    computer: 'window-maximise',
    phone: 'two-factor',
    storage: 'drive',
    'smart-home': 'home',
    printer: 'file',
    camera: 'scan-quick',
    router: 'router',
    unknown: 'help',
  };
</script>

{#snippet tile(device: Device)}
  <button type="button" class={{ offline: !device.online, new: device.new }} onclick={() => onpick(device.mac)}>
    <Icon name={ICONS[device.kind] ?? 'network'} size={24} />
    <strong>{nameOf(device)}</strong>
    <span>
      {device.this_pc ? 'This PC' : KINDS[device.kind]}{device.new ? ' · new' : ''}{device.online ? '' : ' · not here now'}
    </span>
  </button>
{/snippet}

<div class="map" role="group" aria-label="Map of your network">
  <div class="place"><Icon name="open-source" size={24} /><strong>Internet</strong></div>
  <div class="line" aria-hidden="true"></div>
  {#if gate}{@render tile(gate)}{:else}<div class="place"><Icon name="router" size={24} /><strong>Router</strong></div>{/if}
  <div class="line" aria-hidden="true"></div>
  <ul>
    {#each others as device (device.mac)}<li>{@render tile(device)}</li>{/each}
  </ul>
</div>

<style>
  .map {
    display: grid;
    justify-items: center;
  }

  .line {
    width: 2px;
    height: 22px;
    background: var(--hu-border-strong);
  }

  ul {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(150px, 100%), 1fr));
    gap: var(--hu-space-3);
    width: 100%;
    padding: var(--hu-space-4) 0 0;
    border-top: 2px solid var(--hu-border-strong);
  }

  .place,
  button {
    display: grid;
    justify-items: center;
    align-content: start;
    gap: 4px;
    min-width: 130px;
    padding: var(--hu-space-3);
    border: 1.5px solid var(--hu-border);
    border-radius: var(--hu-radius-control);
    background: var(--hu-panel);
    text-align: center;
    overflow-wrap: anywhere;
  }

  li button {
    width: 100%;
    height: 100%;
    min-width: 0;
  }

  button {
    cursor: pointer;
  }

  button:hover {
    background: var(--hu-raised);
  }

  .new {
    border-color: var(--hu-info-text);
  }

  .offline {
    border-style: dashed;
  }

  .offline strong {
    font-weight: 400;
  }

  button span {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }
</style>
