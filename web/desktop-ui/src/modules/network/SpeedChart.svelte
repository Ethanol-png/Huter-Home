<!-- One line over time. Download and upload each get their own chart, so that a
     fast download doesn't flatten the upload. -->
<script lang="ts">
  import { speed, when } from './words';

  interface Props {
    title: string;
    points: readonly { at: string; mbps: number }[];
    /** What the person pays for. */
    plan: number | undefined;
  }

  let { title, points, plan }: Props = $props();

  const W = 360;
  const H = 130;
  const LEFT = 40;
  const RIGHT = 12;
  const TOP = 10;
  const BOTTOM = 8;

  let active = $state<number>();

  const step = (max: number) => {
    const size = 10 ** Math.floor(Math.log10(max));
    return [1, 2, 5, 10].map((n) => n * size).find((n) => n >= max) ?? max;
  };
  const top = $derived(step(Math.max(1, plan ?? 0, ...points.map((p) => p.mbps))));
  const x = (i: number) => LEFT + (points.length < 2 ? 0.5 : i / (points.length - 1)) * (W - LEFT - RIGHT);
  const y = (mbps: number) => TOP + (1 - mbps / top) * (H - TOP - BOTTOM);
  const path = $derived(points.map((p, i) => `${i ? 'L' : 'M'}${x(i).toFixed(1)} ${y(p.mbps).toFixed(1)}`).join(''));
  /** The point with the dot: the latest, or the one under the pointer. */
  const at = $derived(active ?? points.length - 1);
  const dot = $derived(points[at]);
  const shown = $derived(active === undefined ? undefined : points[active]);

  function follow(event: PointerEvent & { currentTarget: SVGSVGElement }) {
    const box = event.currentTarget.getBoundingClientRect();
    const from = ((event.clientX - box.left) / box.width) * W;
    const i = Math.round(((from - LEFT) / (W - LEFT - RIGHT)) * (points.length - 1));
    active = Math.max(0, Math.min(points.length - 1, i));
  }
</script>

<figure>
  <figcaption>
    <strong>{title}</strong>
    <span>{shown ? `${speed(shown.mbps)}, ${when(shown.at)}` : plan ? 'Mbps, dashed line: your plan' : 'Mbps'}</span>
  </figcaption>
  <!-- The table below the charts has the same numbers. -->
  <svg viewBox="0 0 {W} {H}" aria-hidden="true" onpointermove={follow} onpointerleave={() => (active = undefined)}>
    {#each [0, top / 2, top] as value (value)}
      <line class="grid" x1={LEFT} x2={W - RIGHT} y1={y(value)} y2={y(value)} />
      <text x={LEFT - 6} y={y(value) + 4} text-anchor="end">{value}</text>
    {/each}
    {#if plan}
      <line class="plan" x1={LEFT} x2={W - RIGHT} y1={y(plan)} y2={y(plan)} />
    {/if}
    <path d={path} />
    {#if shown && active !== undefined}
      <line class="cross" x1={x(active)} x2={x(active)} y1={TOP} y2={H - BOTTOM} />
    {/if}
    {#if dot}<circle cx={x(at)} cy={y(dot.mbps)} r="5" />{/if}
  </svg>
</figure>

<style>
  figure {
    margin: 0;
    min-width: 0;
  }

  figcaption {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 0 var(--hu-space-3);
    font-size: var(--hu-size-14);
  }

  figcaption span {
    color: var(--hu-text-3);
  }

  svg {
    display: block;
    width: 100%;
    touch-action: pan-y;
  }

  text {
    fill: var(--hu-text-3);
    font: 11px var(--hu-font-body);
  }

  .grid {
    stroke: var(--hu-border);
  }

  .plan {
    stroke: var(--hu-text-3);
    stroke-dasharray: 5 4;
  }

  .cross {
    stroke: var(--hu-border-strong);
  }

  path {
    fill: none;
    stroke: var(--hu-info-text);
    stroke-width: 2;
    stroke-linejoin: round;
  }

  circle {
    fill: var(--hu-info-text);
    stroke: var(--hu-card);
    stroke-width: 2;
  }
</style>
