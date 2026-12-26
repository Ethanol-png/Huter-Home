<script lang="ts">
  // Decoration only: a radar that turns while Hüter is at work. The spots on it
  // stand for nothing that was found; the words beside it say what was.
  import { Mark } from '@huter/design-system';

  let { paused = false }: { paused?: boolean } = $props();

  // Where each spot sits, and when the beam passes it, in seconds.
  const SPOTS = [
    { x: 71, y: 24, at: 0.4 },
    { x: 79, y: 66, at: 0.9 },
    { x: 41, y: 83, at: 1.5 },
    { x: 17, y: 52, at: 2 },
    { x: 30, y: 22, at: 2.4 },
  ] as const;
</script>

<div class={['stage', { paused }]} aria-hidden="true">
  <span class="ring outer"></span>
  <span class="ring middle"></span>
  <span class="beam"></span>
  <span class="pulse"></span>
  {#each SPOTS as { x, y, at } (at)}
    <span class="spot" style:left="{x}%" style:top="{y}%" style:animation-delay="{at}s"></span>
  {/each}
  <span class="core"><Mark height={30} /></span>
</div>

<style>
  .stage {
    position: relative;
    display: grid;
    place-items: center;
    flex: none;
    width: 148px;
    height: 148px;
    border-radius: 50%;
    background: var(--hu-panel);
  }

  .stage > span:not(.core) {
    position: absolute;
    border-radius: 50%;
  }

  .ring {
    border: 1px solid var(--hu-border);
  }

  .outer {
    inset: 0;
  }

  .middle {
    inset: 24%;
  }

  .beam {
    inset: 1px;
    background: conic-gradient(
      transparent 55%,
      color-mix(in srgb, var(--hu-accent) 45%, transparent) 99%,
      var(--hu-accent) 100%
    );
    animation: turn 2.6s linear infinite;
  }

  .pulse {
    inset: 0;
    border: 2px solid var(--hu-accent);
    opacity: 0;
    animation: pulse 2.6s ease-out infinite;
  }

  .spot {
    width: 7px;
    height: 7px;
    margin: -3.5px;
    background: var(--hu-accent);
    opacity: 0;
    animation: blip 2.6s ease-out infinite;
  }

  .core {
    position: relative;
    display: grid;
    place-items: center;
    width: 56px;
    height: 56px;
    border: 1px solid var(--hu-border-strong);
    border-radius: 50%;
    background: var(--hu-card);
  }

  .paused > span {
    animation-play-state: paused;
  }

  @keyframes turn {
    to {
      rotate: 360deg;
    }
  }

  @keyframes pulse {
    from {
      scale: 0.38;
      opacity: 0.8;
    }

    to {
      scale: 1.14;
      opacity: 0;
    }
  }

  @keyframes blip {
    0% {
      scale: 1.8;
      opacity: 1;
    }

    55%,
    100% {
      scale: 1;
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .beam,
    .pulse,
    .spot {
      display: none;
    }
  }
</style>
