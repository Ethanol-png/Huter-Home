<script lang="ts">
  interface Props {
    /** Height in pixels. */
    height?: number;
  }

  let { height = 54 }: Props = $props();
</script>

<!-- The guardian's hands (U) around the home (square) and the person (circle). -->
<svg viewBox="0 0 42 54" {height} width={(height * 42) / 54} aria-hidden="true">
  <path class="home" d="M0 0h12v12H0z" />
  <circle class="person" cx="36" cy="6" r="6" />
  <path class="guard" d="M0 18h12v24h18V18h12v36H0z" />
</svg>

<style>
  svg {
    display: block;
    flex: none;
  }

  .home {
    fill: var(--hu-text);
  }

  .person {
    fill: var(--hu-info);
  }

  .guard {
    fill: var(--hu-brand-yellow);
  }
</style>
