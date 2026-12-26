<script lang="ts">
  import { Button } from '@huter/design-system';

  import { about } from '../../lib/pc/words';
  import { outcome, stepNames } from './deep-words';
  import { deep } from './deep.svelte';
  import ScanStage from './ScanStage.svelte';

  const scanning = $derived(deep.stage === 'scanning');
  const rows = $derived(deep.progress?.rows ?? []);
  const over = $derived(rows.filter((row) => !['waiting', 'running'].includes(row.state.state)).length);
  const title = $derived(scanning ? 'Scanning. Nothing is changed.' : 'Doing what you ticked');
</script>

<section aria-busy="true">
  <div class="head">
    <ScanStage paused={Boolean(deep.progress?.paused)} />
    <h2>{title}</h2>
  </div>
  <!-- Counts finished steps. A percentage of the whole would be made up. -->
  <progress max={rows.length || 1} value={rows.length === 0 ? undefined : over} aria-label="Steps finished"></progress>
  <p class="left">
    {#if deep.progress?.paused === 'asked'}
      Paused.
    {:else if deep.progress?.paused === 'busy'}
      Paused while a game, a film or a presentation fills the screen.
    {:else if deep.progress}
      {about(deep.progress.seconds_left).replace(/^./, (first) => first.toUpperCase())} left
    {:else}
      Starting.
    {/if}
  </p>
  <div class="actions">
    {#if deep.progress?.paused === 'busy'}
      <Button onclick={() => deep.setKeepGoing(true)}>Go on anyway</Button>
    {:else}
      <Button onclick={deep.pause}>{deep.paused ? 'Resume' : 'Pause'}</Button>
    {/if}
    <Button onclick={deep.skip}>Skip step</Button>
    <Button onclick={deep.stop}>Stop</Button>
  </div>

  <ul aria-label="Steps">
    {#each rows as row (row.step)}
      <li class={row.state.state}>
        <strong>{stepNames[row.step]}</strong>
        {#if row.state.state === 'running'}
          <span>{row.seconds_left === null ? '' : about(row.seconds_left)}</span>
          <progress
            max={row.total ?? 1}
            value={row.total === null ? undefined : Math.min(row.done, row.total)}
            aria-label={stepNames[row.step]}
          ></progress>
        {:else if row.state.state === 'waiting'}
          <span>Waiting</span>
        {:else}
          <span>{outcome(row, scanning)}</span>
        {/if}
      </li>
    {/each}
  </ul>
</section>

<style>
  section {
    display: grid;
    gap: var(--hu-space-3);
    padding: var(--hu-space-6);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-5);
  }

  h2 {
    font: 700 1.25rem / 1.3 var(--hu-font-display);
  }

  .left {
    color: var(--hu-text-2);
    font-variant-numeric: tabular-nums;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-3);
  }

  ul {
    margin-top: var(--hu-space-2);
    border-top: 1px solid var(--hu-border);
  }

  li {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: var(--hu-space-1) var(--hu-space-4);
    padding: var(--hu-space-3) 0;
    border-bottom: 1px solid var(--hu-border);
    font-size: var(--hu-size-14);
  }

  li strong {
    font-weight: 600;
  }

  li span {
    color: var(--hu-text-2);
    font-variant-numeric: tabular-nums;
  }

  /* The step being worked on is lit, and each one that ends ticks in. */
  .running strong {
    color: var(--hu-accent-text);
  }

  li:not(.waiting, .running) span {
    animation: done var(--hu-motion-calm) ease-out backwards;
  }

  @keyframes done {
    from {
      opacity: 0;
      translate: 14px 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    li span {
      animation: none;
    }
  }

  .waiting strong {
    color: var(--hu-text-3);
  }

  progress {
    width: 100%;
    height: 8px;
    border: 0;
    border-radius: var(--hu-radius-pill);
    overflow: hidden;
    background: var(--hu-chip);
    accent-color: var(--hu-accent);
  }

  progress::-webkit-progress-bar {
    background: var(--hu-chip);
  }

  progress::-webkit-progress-value {
    border-radius: var(--hu-radius-pill);
    background:
      linear-gradient(100deg, transparent 40%, rgb(255 255 255 / 65%) 50%, transparent 60%) 0 0 / 200px 100%,
      var(--hu-accent);
    animation: shine 1.1s linear infinite;
  }

  progress:indeterminate {
    appearance: none;
    background: linear-gradient(90deg, var(--hu-chip) 35%, var(--hu-accent) 50%, var(--hu-chip) 65%) 100% 0 / 300% 100%;
    animation: along 1.6s linear infinite;
  }

  progress:indeterminate::-webkit-progress-bar {
    background: transparent;
  }

  @keyframes shine {
    to {
      background-position: 200px 0;
    }
  }

  @keyframes along {
    to {
      background-position: 0 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    progress::-webkit-progress-value {
      animation: none;
    }

    progress:indeterminate {
      background: var(--hu-chip);
      animation: none;
    }
  }
</style>
