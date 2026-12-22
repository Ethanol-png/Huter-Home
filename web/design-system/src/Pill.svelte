<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    kind?: 'info' | 'accent' | 'danger' | 'muted';
    children: Snippet;
  }

  let { kind = 'muted', children }: Props = $props();
</script>

<span class={kind}>{@render children()}</span>

<style>
  span {
    display: inline-flex;
    align-items: center;
    padding: 3px 7px;
    border-radius: var(--hu-radius-pill);
    background: var(--hu-chip);
    color: var(--hu-text-2);
    font: 700 0.625rem / 1 var(--hu-font-display);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    white-space: nowrap;
  }

  .info,
  .accent,
  .danger {
    padding: 5px 9px;
    font-size: 0.6875rem;
  }

  .info {
    background: var(--hu-badge);
    color: var(--hu-on-info);
  }

  .accent {
    background: var(--hu-accent);
    color: var(--hu-on-accent);
  }

  .danger {
    background: var(--hu-danger);
    color: var(--hu-on-danger);
  }
</style>
