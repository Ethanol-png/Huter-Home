<script lang="ts">
  import { Select, type SelectOption } from '@huter/design-system';
  import { onMount } from 'svelte';

  import { splitPath } from '../../lib/pc/words';
  import { places } from './stores.svelte';

  onMount(places.load);

  const options = $derived<SelectOption[]>(
    places.all.map((place) =>
      place.id === 'own'
        ? {
            value: place.id,
            label: 'My folders',
            detail: place.folders.map((path) => splitPath(path).name).join(', '),
            tag: 'Recommended',
          }
        : { value: place.id, label: `Drive ${place.id}`, detail: 'Everything on this drive. Takes longer.' },
    ),
  );
</script>

<Select label="Where to look" {options} bind:value={places.picked} />
{#if places.error}<p role="alert">{places.error}</p>{/if}
