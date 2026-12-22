<script lang="ts">
  interface Props {
    /** Shown with two digits: 1 becomes 01. */
    number: number;
  }

  let { number }: Props = $props();
</script>

<span aria-hidden="true">{String(number).padStart(2, '0')}</span>

<style>
  span {
    display: inline-grid;
    place-items: center;
    width: 26px;
    height: 20px;
    background: var(--hu-accent);
    color: var(--hu-on-accent);
    font: 700 0.8125rem / 1 var(--hu-font-display);
  }
</style>
