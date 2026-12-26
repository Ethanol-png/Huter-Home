<script lang="ts">
  // Decoration only: files lie in a heap while Hüter looks through them, and
  // settle into rows when it is done.
  let { settled }: { settled: boolean } = $props();
</script>

<div class={['tiles', { settled }]} aria-hidden="true">
  {#each { length: 24 }, at (at)}
    <span style:--across={at % 12} style:--down={Math.floor(at / 12)}></span>
  {/each}
</div>

<style>
  .tiles {
    display: grid;
    grid-template-columns: repeat(12, 18px);
    gap: 8px;
    width: max-content;
    max-width: 100%;
    margin: var(--hu-space-3) 0 var(--hu-space-5);
    padding: 12px;
    overflow: hidden;
  }

  span {
    --lie: translate(6px, -5px) rotate(14deg);

    width: 18px;
    height: 22px;
    border: 1px solid var(--hu-border);
    border-radius: 3px;
    background: var(--hu-card);
    transform: var(--lie);
  }

  span:nth-child(3n) {
    --lie: translate(-7px, 6px) rotate(-21deg);
  }

  span:nth-child(4n + 1) {
    --lie: translate(4px, 9px) rotate(32deg);
  }

  span:nth-child(5n + 2) {
    --lie: translate(-9px, -4px) rotate(-9deg);
  }

  /* While it looks, a wave runs along the heap and lifts each file in turn. */
  .tiles:not(.settled) span {
    animation: look 1.5s ease-in-out infinite;
    animation-delay: calc(var(--across) * 80ms + var(--down) * 40ms);
  }

  /* Done: they drop into their rows from left to right, with a flash. */
  .settled span {
    transform: none;
    animation: settle 420ms cubic-bezier(0.2, 1.4, 0.4, 1) backwards;
    animation-delay: calc(var(--across) * 35ms + var(--down) * 60ms);
  }

  @keyframes look {
    30% {
      border-color: var(--hu-accent);
      background: color-mix(in srgb, var(--hu-accent) 35%, var(--hu-card));
      transform: translate(0, -7px) scale(1.12);
    }

    60%,
    100% {
      transform: var(--lie);
    }
  }

  @keyframes settle {
    from {
      border-color: var(--hu-accent);
      background: var(--hu-accent);
      transform: var(--lie);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .tiles span {
      animation: none;
    }
  }
</style>
