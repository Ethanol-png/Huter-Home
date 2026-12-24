<script lang="ts">
  import { onMount } from 'svelte';

  import type { About } from '../../lib/bindings/pc/About';
  import type { Battery } from '../../lib/bindings/pc/Battery';
  import type { Crashes } from '../../lib/bindings/pc/Crashes';
  import type { DriveCard as Drive } from '../../lib/bindings/pc/DriveCard';
  import { pc, type PcApi } from '../../lib/pc/api';
  import AboutPc from './AboutPc.svelte';
  import BatteryCard from './BatteryCard.svelte';
  import DeviceList from './DeviceList.svelte';
  import DriveCard from './DriveCard.svelte';

  let drives = $state.raw<Drive[] | null>(null);
  let battery = $state.raw<Battery | null>(null);
  let crashes = $state.raw<Crashes | null>(null);
  let about = $state.raw<About | null>(null);
  let errors = $state<string[]>([]);

  /** Each part comes when it's ready, and one that fails doesn't hide the others. */
  async function load<T>(read: (api: PcApi) => Promise<T>, show: (value: T) => void) {
    try {
      show(await read(await pc()));
    } catch (reason) {
      errors.push(String(reason));
    }
  }

  onMount(() => {
    void load((api) => api.pcDrives(), (found) => (drives = found));
    void load((api) => api.pcBattery(), (found) => (battery = found));
    void load((api) => api.pcAbout(), (found) => (about = found));
    void load((api) => api.pcCrashes(), (found) => (crashes = found));
  });
</script>

{#each errors as error (error)}<p role="alert">{error}</p>{/each}

<section aria-labelledby="drives">
  <h2 id="drives">Drives</h2>
  {#if drives}
    <ul class="cards">
      {#each drives as drive, index (index)}
        <li><DriveCard {drive} /></li>
      {:else}
        <li>Windows lists no drives.</li>
      {/each}
    </ul>
  {:else if errors.length === 0}
    <p>Asking the drives how they are.</p>
  {/if}
</section>

{#if battery}
  <section aria-labelledby="battery">
    <h2 id="battery">Battery</h2>
    <BatteryCard {battery} />
  </section>
{/if}

{#if crashes}
  <section aria-labelledby="crashes">
    <h2 id="crashes">Crashes in the last 30 days</h2>
    <ul>
      <li>Restarts after Windows wasn't shut down properly: {crashes.unexpected_restarts}</li>
      <li>Blue screens: {crashes.blue_screens}</li>
    </ul>
    {#if crashes.blue_screens > 1}
      <p>Faulty memory is one possible cause. You can test it: open Start and type "Windows Memory Diagnostic".</p>
    {/if}
  </section>
{/if}

{#if about}
  <section aria-labelledby="about">
    <h2 id="about">About this PC</h2>
    <AboutPc {about} />
  </section>
{/if}

<section aria-labelledby="devices">
  <h2 id="devices">Devices and drivers</h2>
  <DeviceList maker={about?.maker ?? null} />
</section>

<style>
  section {
    margin-bottom: var(--hu-space-6);
  }

  h2 {
    margin-bottom: var(--hu-space-3);
    font: 700 1.125rem / 1.35 var(--hu-font-display);
  }

  p {
    margin-bottom: var(--hu-space-4);
    color: var(--hu-text-2);
  }

  .cards {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--hu-space-4);
  }
</style>
