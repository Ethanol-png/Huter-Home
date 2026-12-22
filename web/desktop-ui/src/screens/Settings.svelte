<script lang="ts">
  import { Select, type SelectOption } from '@huter/design-system';

  import { appVersion } from '../lib/backend';
  import { applyTheme, savedTheme, type Theme } from '../lib/theme';
  import ScreenHeader from '../shell/ScreenHeader.svelte';

  const themes: readonly SelectOption<Theme>[] = [
    { value: 'night', label: 'Night', detail: 'Light text on black.' },
    { value: 'paper', label: 'Paper', detail: 'Black text on warm paper.' },
    { value: 'system', label: 'Same as Windows', detail: 'Follows the light or dark setting of this PC.' },
  ];

  let theme = $state<Theme | null>(savedTheme());
</script>

<ScreenHeader title="Settings" intro="These stay on this PC." />
<div>
  <Select label="Theme" options={themes} bind:value={theme} onchange={applyTheme} />
  <section>
    <h2>About</h2>
    {#await appVersion() then version}
      {#if version}<p>Version {version}</p>{/if}
    {/await}
    <p>Hüter Home is free software under the GNU General Public License, version 3 or later.</p>
    <p>The source code is at github.com/Ethanol-png/Huter-Home.</p>
  </section>
</div>

<style>
  div {
    display: grid;
    gap: var(--hu-space-6);
    max-width: 420px;
  }

  h2 {
    font: 700 1.125rem / 1.35 var(--hu-font-display);
  }

  p {
    margin-top: var(--hu-space-2);
    color: var(--hu-text-2);
  }
</style>
