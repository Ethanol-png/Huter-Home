<script lang="ts">
  interface Props {
    /** 0 to 100, or `null` when nothing has been checked. */
    score: number | null;
    urgent?: boolean;
    /** Width and height in pixels. */
    size?: number;
    caption: string;
    /** A check is running. */
    busy?: boolean;
  }

  let { score, urgent = false, size = 156, caption, busy = false }: Props = $props();

  /** What is drawn on the way to `score`. No score is never drawn as a number. */
  let shown = $state<number | null>(null);
  let from = 0;

  $effect(() => {
    const to = score;
    if (to === null || matchMedia('(prefers-reduced-motion: reduce)').matches) {
      shown = to;
      from = to ?? 0;
      return;
    }
    const start = from;
    const began = performance.now();
    let frame = 0;
    const step = (now: number) => {
      const done = Math.min(1, Math.max(0, (now - began) / 700));
      from = start + (to - start) * (1 - (1 - done) ** 3);
      shown = Math.round(from);
      if (done < 1) frame = requestAnimationFrame(step);
    };
    step(began);
    return () => cancelAnimationFrame(frame);
  });

  const radius = 72;
  const around = 2 * Math.PI * radius;
</script>

<div class="ring" style:width="{size}px" style:height="{size}px">
  <svg viewBox="0 0 156 156" aria-hidden="true">
    <circle class="track" cx="78" cy="78" r={radius} />
    {#if shown !== null && shown > 0}
      <circle
        class={['value', { urgent }]}
        cx="78"
        cy="78"
        r={radius}
        stroke-dasharray="{(around * shown) / 100} {around}"
        transform="rotate(-90 78 78)"
      />
    {/if}
    {#if busy}
      <circle class="sweep" cx="78" cy="78" r={radius} stroke-dasharray="{around / 6} {around}" />
    {/if}
  </svg>
  <p>
    <strong>{shown ?? '–'}</strong>
    <span>{caption}</span>
    <span class="hu-hidden">{score === null ? ': not checked yet' : ' out of 100'}</span>
  </p>
</div>

<style>
  .ring {
    position: relative;
    display: grid;
    place-items: center;
    flex: none;
  }

  svg {
    position: absolute;
    inset: 0;
  }

  circle {
    fill: none;
    stroke-width: 12;
  }

  .track {
    stroke: var(--hu-chip);
  }

  .value {
    stroke: var(--hu-accent);
    stroke-linecap: round;
  }

  .sweep {
    stroke: var(--hu-text);
    stroke-linecap: round;
    opacity: 0.45;
    transform-origin: center;
    animation: turn 0.9s linear infinite;
  }

  @keyframes turn {
    to {
      rotate: 360deg;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .sweep {
      display: none;
    }
  }

  .value.urgent {
    stroke: var(--hu-danger);
  }

  p {
    display: grid;
    justify-items: center;
    gap: 8px;
    padding-top: 4px;
  }

  strong {
    font: 900 3.375rem / 0.8 var(--hu-font-display);
  }

  span:not(:global(.hu-hidden)) {
    color: var(--hu-text-3);
    font: 700 0.625rem / 1 var(--hu-font-display);
    text-transform: uppercase;
  }
</style>
