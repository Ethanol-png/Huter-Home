<script lang="ts">
  import PartNav from '../../lib/PartNav.svelte';
  import { route } from '../../lib/route.svelte';
  import Guide from './Guide.svelte';
  import Permissions from './Permissions.svelte';
  import Photos from './Photos.svelte';
  import Settings from './Settings.svelte';

  const PARTS = [
    { id: '', title: 'Settings' },
    { id: 'apps', title: 'App permissions' },
    { id: 'photos', title: 'Photo cleaner' },
    { id: 'opt-out', title: 'Opt out' },
    { id: 'leaks', title: 'If your details leak' },
  ] as const;

  const part = $derived(PARTS.find((p) => p.id === route.part)?.id ?? '');
</script>

<PartNav page="privacy" label="Privacy" parts={PARTS} current={part} />

<div class="part">
  {#if part === 'apps'}
    <Permissions />
  {:else if part === 'photos'}
    <Photos />
  {:else if part === 'opt-out'}
    {#key part}<Guide id="data-brokers-au" />{/key}
  {:else if part === 'leaks'}
    {#key part}<Guide id="breach" />{/key}
  {:else}
    <Settings />
  {/if}
</div>

<style>
  .part {
    max-width: 960px;
  }
</style>
