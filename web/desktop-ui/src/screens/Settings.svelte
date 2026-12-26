<script lang="ts">
  import { Select, type SelectOption } from '@huter/design-system';

  import { appVersion } from '../lib/backend';
  import PartNav from '../lib/PartNav.svelte';
  import { route } from '../lib/route.svelte';
  import { applyTheme, savedTheme, type Theme } from '../lib/theme';
  import ScreenHeader from '../shell/ScreenHeader.svelte';
  import Data from './trust/Data.svelte';
  import HealthReport from './trust/HealthReport.svelte';
  import Report from './trust/Report.svelte';
  import Trust from './trust/Trust.svelte';
  import Updates from './update/Updates.svelte';

  const PARTS = [
    { id: '', title: 'General' },
    { id: 'trust', title: 'Trust' },
    { id: 'health', title: 'Health report' },
    { id: 'report', title: 'Support report' },
    { id: 'data', title: 'Your data' },
  ] as const;

  const part = $derived(PARTS.find((p) => p.id === route.part)?.id ?? '');

  const themes: readonly SelectOption<Theme>[] = [
    { value: 'night', label: 'Night', detail: 'Light text on black.' },
    { value: 'paper', label: 'Paper', detail: 'Black text on warm paper.' },
    { value: 'system', label: 'Same as Windows', detail: 'Follows the light or dark setting of this PC.' },
  ];

  let theme = $state<Theme | null>(savedTheme());
</script>

<ScreenHeader title="Settings" intro="These stay on this PC." />

<PartNav page="settings" label="Settings" parts={PARTS} current={part} />

{#if part === 'trust'}
  <div class="part wide"><Trust /></div>
{:else if part === 'health'}
  <div class="part wide"><HealthReport /></div>
{:else if part === 'report'}
  <div class="part wide"><Report /></div>
{:else if part === 'data'}
  <div class="part wide"><Data /></div>
{:else}
  <div class="part">
    <Select label="Theme" options={themes} bind:value={theme} onchange={applyTheme} />
    <Updates />
    <section>
      <h2>About</h2>
      {#await appVersion() then version}
        {#if version}<p>Version {version}</p>{/if}
      {/await}
      <p>Hüter Home is free software under the GNU General Public License, version 3 or later.</p>
      <p>The source code is at github.com/Ethanol-png/Huter-Home.</p>
    </section>
  </div>
{/if}

<style>
  .part {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--hu-space-6);
    max-width: 420px;
  }

  .wide {
    max-width: 960px;
  }

  h2 {
    font: 700 1.125rem / 1.35 var(--hu-font-display);
  }

  p {
    margin-top: var(--hu-space-2);
    color: var(--hu-text-2);
  }
</style>
