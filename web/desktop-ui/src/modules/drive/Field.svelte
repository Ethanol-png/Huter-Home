<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { HTMLInputAttributes } from 'svelte/elements';

  interface Props extends Omit<HTMLInputAttributes, 'value'> {
    label: string;
    value: string;
    hint?: string;
    /** Shown in place of the hint, and read out. */
    error?: string;
    /** Hides what is typed, with a button to show it. */
    secret?: boolean;
    children?: Snippet;
  }

  let { label, value = $bindable(), hint, error, secret = false, children, ...rest }: Props = $props();

  const id = $props.id();
  let shown = $state(false);
</script>

<div class="field">
  <label for={id}>{label}</label>
  <span class="box">
    <input
      {...rest}
      {id}
      type={secret && !shown ? 'password' : 'text'}
      spellcheck="false"
      autocapitalize="off"
      aria-invalid={error ? 'true' : undefined}
      aria-describedby={error || hint ? `${id}-note` : undefined}
      bind:value
    />
    {#if secret}
      <button type="button" aria-pressed={shown} aria-label="Show what is typed in {label}" onclick={() => (shown = !shown)}>
        {shown ? 'Hide' : 'Show'}
      </button>
    {/if}
  </span>
  {#if error || hint}
    <p id="{id}-note" class={{ error }} role={error ? 'alert' : undefined}>{error || hint}</p>
  {/if}
  {@render children?.()}
</div>

<style>
  .field {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 6px;
  }

  label {
    font-weight: 600;
    font-size: var(--hu-size-14);
  }

  .box {
    display: flex;
    min-height: 44px;
    border: 1.5px solid var(--hu-border-strong);
    border-radius: var(--hu-radius-control);
    background: var(--hu-panel);
  }

  .box:focus-within {
    outline: 2px solid var(--hu-focus);
    outline-offset: 2px;
  }

  input {
    flex: 1;
    min-width: 0;
    padding: 0 var(--hu-space-4);
    border: 0;
    background: none;
    outline: none;
  }

  /* Windows' own eye would be a second way to do what "Show" does. */
  input::-ms-reveal {
    display: none;
  }

  button {
    padding: 0 var(--hu-space-4);
    border: 0;
    background: none;
    color: var(--hu-accent-text);
    font-weight: 600;
    font-size: var(--hu-size-14);
    cursor: pointer;
  }

  p {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }

  .error {
    color: var(--hu-danger-text);
  }
</style>
