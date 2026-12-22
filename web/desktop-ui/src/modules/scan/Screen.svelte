<script lang="ts">
  import PartNav from '../../lib/PartNav.svelte';
  import { route } from '../../lib/route.svelte';
  import { job } from '../clean/job.svelte';
  import Activity from './Activity.svelte';
  import Quarantine from './Quarantine.svelte';
  import Secrets from './Secrets.svelte';
  import Scan from './Scan.svelte';

  const PARTS = [
    { id: '', title: 'Scan', screen: Scan },
    { id: 'quarantine', title: 'Quarantine', screen: Quarantine },
    { id: 'activity', title: 'Activity', screen: Activity },
    { id: 'secrets', title: 'Secret files', screen: Secrets },
  ] as const;

  const part = $derived(PARTS.find((p) => p.id === route.part) ?? PARTS[0]);
  const Part = $derived(part.screen);
</script>

<PartNav page="scan" label="Scan and remove" parts={PARTS} current={part.id} />

<div class="part">
  <Part />
</div>
<p class="hu-hidden" role="status">{job.label ?? ''}</p>

<style>
  .part {
    max-width: 960px;
  }
</style>
