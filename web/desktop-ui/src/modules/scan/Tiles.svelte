<script lang="ts">
  // Decoration only: files lie in a heap while Hüter looks through them, and
  // settle into rows when it is done.
  let { settled }: { settled: boolean } = $props();
</script>

<div class={['tiles', { settled }]} aria-hidden="true">
  {#each { length: 24 }, at (at)}<span></span>{/each}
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
    width: 18px;
    height: 22px;
    border: 1px solid var(--hu-border);
    border-radius: 3px;
    background: var(--hu-card);
    transform: translate(6px, -5px) rotate(14deg);
    transition: transform 160ms ease-out;
  }

  span:nth-child(3n) {
    transform: translate(-7px, 6px) rotate(-21deg);
  }

  span:nth-child(4n + 1) {
    transform: translate(4px, 9px) rotate(32deg);
  }

  span:nth-child(5n + 2) {
    transform: translate(-9px, -4px) rotate(-9deg);
  }

  .settled span {
    transform: none;
  }

  /* One row after the other, 120 ms from first to last. */
  .settled span:nth-child(n + 13) {
    transition-delay: 120ms;
  }

  @media (prefers-reduced-motion: reduce) {
    span {
      transition: none;
    }
  }
</style>
