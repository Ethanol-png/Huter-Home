<script lang="ts">
  interface Props {
    /** 0 to 100, or `null` when nothing has been checked. */
    score: number | null;
    urgent?: boolean;
    /** Width and height in pixels. */
    size?: number;
    caption: string;
  }

  let { score, urgent = false, size = 156, caption }: Props = $props();

  const radius = 72;
  const around = 2 * Math.PI * radius;
</script>

<div class="ring" style:width="{size}px" style:height="{size}px">
  <svg viewBox="0 0 156 156" aria-hidden="true">
    <circle class="track" cx="78" cy="78" r={radius} />
    {#if score !== null && score > 0}
      <circle
        class="value"
        class:urgent
        cx="78"
        cy="78"
        r={radius}
        stroke-dasharray="{(around * score) / 100} {around}"
        transform="rotate(-90 78 78)"
      />
    {/if}
  </svg>
  <p>
    <strong>{score ?? '–'}</strong>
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
    transition: stroke-dasharray var(--hu-motion-calm) ease-out;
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
