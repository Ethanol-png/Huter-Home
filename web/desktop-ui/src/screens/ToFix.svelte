<script lang="ts">
  import { FindingCard } from '@huter/design-system';

  import { dashboard } from '../lib/dashboard.svelte';
  import { toFix } from '../lib/findings';
  import ScreenHeader from '../shell/ScreenHeader.svelte';

  const top = $derived(dashboard.data?.overview.top ?? []);
  const rank = (id: string) => (top.includes(id) ? top.indexOf(id) : top.length);
  const list = $derived(toFix(dashboard.findings).toSorted((a, b) => rank(a.id) - rank(b.id)));
</script>

<ScreenHeader title="Things to fix" intro="The most important first. Nothing here has been changed." />
<div>
  {#each list as finding (finding.id)}
    <FindingCard
      status={finding.status}
      title={finding.words.title}
      means={finding.words.means}
      willDo={finding.words.will_do}
      evidence={finding.evidence}
    />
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
