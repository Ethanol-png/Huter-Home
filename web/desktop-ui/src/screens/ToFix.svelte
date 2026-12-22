<script lang="ts">
  import { dashboard } from '../lib/dashboard.svelte';
  import FindingItem from '../lib/FindingItem.svelte';
  import { toFix } from '../lib/findings';
  import ScreenHeader from '../shell/ScreenHeader.svelte';
  import SetUp from './SetUp.svelte';

  const top = $derived(dashboard.data?.overview.top ?? []);
  const rank = (id: string) => (top.includes(id) ? top.indexOf(id) : top.length);
  const list = $derived(toFix(dashboard.findings).toSorted((a, b) => rank(a.id) - rank(b.id)));
</script>

<ScreenHeader title="Things to fix" intro="The most important first. Nothing changes without your click." />
<SetUp />
<div>
  {#each list as finding (finding.id)}
    <FindingItem {finding} />
  {:else}
    <p>Nothing to fix right now.</p>
  {/each}
</div>

<style>
  div {
    display: grid;
    gap: var(--hu-space-4);
    max-width: 760px;
  }
</style>
