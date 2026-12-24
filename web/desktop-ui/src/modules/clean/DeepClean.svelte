<script lang="ts">
  import { Button } from '@huter/design-system';

  import { date, size } from '../../lib/pc/words';
  import { deep } from './deep.svelte';
  import DeepHeld from './DeepHeld.svelte';
  import DeepProgress from './DeepProgress.svelte';
  import DeepReport from './DeepReport.svelte';
  import DeepReview from './DeepReview.svelte';
  import Start from './Start.svelte';

  void deep.load();
</script>

{#if deep.error && !deep.at}<p class="problem" role="alert">{deep.error}</p>{/if}

{#if deep.stage === 'scanning' || deep.stage === 'applying'}
  <DeepProgress />
{:else if deep.stage === 'review'}
  <DeepReview />
{:else if deep.stage === 'held'}
  <DeepHeld />
{:else if deep.stage === 'report'}
  <DeepReport />
{:else}
  <Start
    title="Deep Clean"
    text="One scan of your protection settings, junk, browser data, the recycle bin, app, Windows and driver updates, slow start-up items and your PC's health. The scan changes nothing. You then see everything and tick what should happen."
    action="Start deep scan"
    onstart={deep.scan}
  />
  {#if deep.last}
    <p class="last">
      Last time, on {date(deep.last.at.slice(0, 10))}, {size(deep.last.bytes)} was cleared.
      <Button kind="quiet" onclick={deep.showLast}>See the report</Button>
    </p>
  {/if}
{/if}

<style>
  .problem {
    margin-bottom: var(--hu-space-4);
    color: var(--hu-text);
  }

  .last {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-3);
    margin-top: var(--hu-space-4);
    color: var(--hu-text-2);
  }
</style>
