<script lang="ts">
  import { onMount } from 'svelte';

  import Note from '../drive/Note.svelte';
  import type { NetworkApi, News } from './api';
  import { networkApi } from './api';
  import Apps from './Apps.svelte';
  import Devices from './Devices.svelte';
  import Doors from './Doors.svelte';
  import Firewall from './Firewall.svelte';
  import Speed from './Speed.svelte';
  import Tabs from './Tabs.svelte';
  import Wifi from './Wifi.svelte';

  type Tab = 'devices' | 'doors' | 'speed' | 'apps' | 'wifi' | 'firewall';

  let api = $state.raw<NetworkApi>();
  let tab = $state<Tab>('devices');
  let newDevices = $state(0);
  let newApps = $state(0);
  let news = $state.raw<News>();

  const tabs = $derived([
    { id: 'devices' as const, label: 'Devices', count: newDevices },
    { id: 'doors' as const, label: 'Open doors' },
    { id: 'speed' as const, label: 'Speed' },
    { id: 'apps' as const, label: 'Apps', count: newApps },
    { id: 'wifi' as const, label: 'Wi-Fi and DNS' },
    { id: 'firewall' as const, label: 'Firewall and travel' },
  ]);

  onMount(() => {
    let stop: (() => void) | undefined;
    let gone = false;
    void (async () => {
      const ready = await networkApi();
      if (gone) return;
      api = ready;
      stop = ready.onNews((now) => {
        news = now;
        if (now.kind === 'device') newDevices += 1;
        else newApps += 1;
      });
      newApps = await ready.apps().then(
        (apps) => apps.new.length,
        () => 0,
      );
    })();
    return () => {
      gone = true;
      stop?.();
    };
  });
</script>

{#if api}
  <div class="page">
    {#if news}
      <Note status="info">
        {news.kind === 'device'
          ? `A new device is on your network: ${news.name ?? 'it gave no name'}. See “Devices”.`
          : `${news.name} used the network for the first time. See “Apps”.`}
      </Note>
    {/if}
    <Tabs label="Parts of the network screen" {tabs} prefix="network" bind:active={tab} />
    <div class="panel" role="tabpanel" id="network-{tab}" aria-labelledby="network-{tab}-tab">
      {#if tab === 'devices'}<Devices {api} bind:count={newDevices} />
      {:else if tab === 'doors'}<Doors {api} />
      {:else if tab === 'speed'}<Speed {api} />
      {:else if tab === 'apps'}<Apps {api} bind:count={newApps} />
      {:else if tab === 'wifi'}<Wifi {api} />
      {:else}<Firewall {api} />{/if}
    </div>
  </div>
{/if}

<style>
  .page,
  .panel {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--hu-space-4);
    max-width: 980px;
  }
</style>
