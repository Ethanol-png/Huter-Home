<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { HTMLButtonAttributes } from 'svelte/elements';

  import Icon from './Icon.svelte';

  interface Props extends HTMLButtonAttributes {
    /** `danger` is only for the last step of something that can't be undone. */
    kind?: 'primary' | 'secondary' | 'quiet' | 'danger';
    icon?: string;
    children: Snippet;
  }

  let { kind = 'secondary', icon, children, type = 'button', ...rest }: Props = $props();
</script>

<button {...rest} {type} class={kind}>
  {#if icon}<Icon name={icon} size={18} />{/if}
  {@render children()}
</button>

<style>
  button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--hu-space-2);
    min-height: 42px;
    padding: 0 var(--hu-space-5);
    border: 1.5px solid var(--hu-border-strong);
    border-radius: var(--hu-radius-control);
    background: transparent;
    font: 700 0.9375rem / 1 var(--hu-font-display);
    cursor: pointer;
    transition: background-color var(--hu-motion-fast);
  }

  button:hover:not(:disabled) {
    background: var(--hu-raised);
  }

  button:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .primary {
    border-color: transparent;
    background: var(--hu-accent);
    color: var(--hu-on-accent);
  }

  .primary:hover:not(:disabled) {
    background: var(--hu-accent-hover);
  }

  .quiet {
    min-height: 0;
    padding: 2px 0;
    border: 0;
    border-bottom: 1.5px solid currentColor;
    border-radius: 0;
    color: var(--hu-accent-text);
    font: 600 var(--hu-size-14) / 1.2 var(--hu-font-body);
  }

  .danger {
    border-color: transparent;
    background: var(--hu-danger);
    color: var(--hu-on-danger);
  }

  .danger:hover:not(:disabled) {
    background: var(--hu-danger);
    filter: brightness(1.08);
  }
</style>
