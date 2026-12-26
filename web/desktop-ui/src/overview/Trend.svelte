<!-- How the safety score has moved. Nothing shows until there are two days to compare. -->
<script lang="ts">
  import type { Dashboard } from '../lib/bindings/Dashboard';
  import type { ScoreDay } from '../lib/bindings/trust/ScoreDay';
  import { loadScores } from '../lib/backend';
  import { trend } from '../lib/trend';

  /** The newest check, so the line is read again after each one. */
  let { checked }: { checked: Dashboard | null } = $props();

  let days = $state.raw<ScoreDay[]>([]);

  $effect(() => {
    void checked;
    loadScores().then(
      (found) => (days = found),
      // An older line could be mistaken for today's, so it goes.
      () => (days = []),
    );
  });

  const shown = $derived(trend(days));
</script>

{#if shown}
  <section aria-labelledby="trend-title">
    <div>
      <h2 id="trend-title">Your score over time</h2>
      <p>{shown.says}</p>
    </div>
    <svg viewBox="0 0 100 32" preserveAspectRatio="none" aria-hidden="true">
      <polyline points={shown.points} />
    </svg>
  </section>
{/if}

<style>
  section {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(120px, 280px);
    align-items: center;
    gap: var(--hu-space-4);
    margin-top: var(--hu-space-4);
    padding: var(--hu-space-4);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  h2 {
    font: 700 1rem / 1.35 var(--hu-font-display);
  }

  p {
    color: var(--hu-text-2);
    font-size: var(--hu-size-14);
  }

  svg {
    width: 100%;
    height: 48px;
    overflow: visible;
  }

  polyline {
    fill: none;
    stroke: var(--hu-text-2);
    stroke-width: 2;
    vector-effect: non-scaling-stroke;
  }
</style>
