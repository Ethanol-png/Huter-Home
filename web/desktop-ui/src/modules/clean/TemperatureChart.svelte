<script lang="ts">
  import type { DriveDay } from '../../lib/bindings/pc/DriveDay';
  import { day } from '../../lib/pc/words';

  let { days }: { days: DriveDay[] } = $props();

  const HEIGHT = 72;
  /** Room for the dots at the edges. */
  const EDGE = 6;

  let width = $state(600);
  let picked = $state<number | null>(null);

  const points = $derived(days.flatMap(({ at, temperature }) => (temperature === null ? [] : [{ at: Date.parse(at), temperature }])));
  const lowest = $derived(Math.min(...points.map((point) => point.temperature)));
  const highest = $derived(Math.max(...points.map((point) => point.temperature)));

  const placed = $derived.by(() => {
    const first = points[0]?.at ?? 0;
    const span = Math.max((points.at(-1)?.at ?? 0) - first, 1);
    // At least ten degrees high, or two degrees of noise would look like a mountain.
    const middle = (lowest + highest) / 2;
    const range = Math.max(highest - lowest, 10);
    return points.map((point) => ({
      ...point,
      x: EDGE + ((point.at - first) / span) * (width - 2 * EDGE),
      y: EDGE + (0.5 - (point.temperature - middle) / range) * (HEIGHT - 2 * EDGE),
    }));
  });

  const line = $derived(placed.map(({ x, y }) => `${x.toFixed(1)},${y.toFixed(1)}`).join(' '));
  const shown = $derived(placed[picked ?? placed.length - 1]);

  function pick(event: PointerEvent & { currentTarget: HTMLElement }) {
    const x = event.clientX - event.currentTarget.getBoundingClientRect().left;
    picked = placed.reduce((best, point, index) => (Math.abs(point.x - x) < Math.abs((placed[best]?.x ?? 0) - x) ? index : best), 0);
  }
</script>

{#if points.length > 1 && shown}
  <figure>
    <figcaption>
      <span>Temperature since {day(points[0]?.at ?? 0)}: {lowest} to {highest} °C</span>
      <span class="value">{day(shown.at)}: <strong>{shown.temperature} °C</strong></span>
    </figcaption>
    <!-- The caption says the same in words, and the pointer only picks a day to read. -->
    <div role="presentation" bind:clientWidth={width} onpointermove={pick} onpointerleave={() => (picked = null)}>
      <svg {width} height={HEIGHT} viewBox="0 0 {width} {HEIGHT}" aria-hidden="true">
        {#if picked !== null}<line x1={shown.x} x2={shown.x} y1="0" y2={HEIGHT} />{/if}
        <polyline points={line} />
        <circle cx={shown.x} cy={shown.y} r="4" />
      </svg>
    </div>
  </figure>
{/if}

<style>
  figure {
    margin: 0;
    padding-top: var(--hu-space-4);
    border-top: 1px solid var(--hu-border);
  }

  figcaption {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 0 var(--hu-space-4);
    margin-bottom: var(--hu-space-2);
    color: var(--hu-text-2);
    font-size: var(--hu-size-14);
  }

  .value {
    font-variant-numeric: tabular-nums;
  }

  strong {
    color: var(--hu-text);
  }

  div {
    overflow: hidden;
  }

  svg {
    display: block;
  }

  polyline {
    fill: none;
    stroke: var(--hu-info);
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  line {
    stroke: var(--hu-border-strong);
  }

  /* The ring keeps the dot apart from the line under it. */
  circle {
    fill: var(--hu-info);
    stroke: var(--hu-card);
    stroke-width: 2;
  }
</style>
