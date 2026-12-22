<script lang="ts">
  import { Button } from '@huter/design-system';
  import type { Snippet } from 'svelte';

  import { job } from './job.svelte';

  interface Props {
    title: string;
    text: string;
    action: string;
    onstart: () => void;
    /** Choices to make before the start. */
    children?: Snippet;
  }

  let { title, text, action, onstart, children }: Props = $props();
</script>

<section>
  <h2>{title}</h2>
  <p>{text}</p>
  {#if children}<div class="choice">{@render children()}</div>{/if}
  <Button kind="primary" onclick={onstart} disabled={job.label !== null}>{action}</Button>
  {#if job.label !== null}<p class="wait">Still busy: {job.label}.</p>{/if}
</section>

<style>
  section {
    display: grid;
    justify-items: start;
    gap: var(--hu-space-3);
    padding: var(--hu-space-6);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  h2 {
    font: 700 1.25rem / 1.3 var(--hu-font-display);
  }

  p {
    max-width: 62ch;
    margin-bottom: var(--hu-space-2);
    color: var(--hu-text-2);
  }

  .choice {
    width: min(100%, 380px);
    margin-bottom: var(--hu-space-2);
  }

  .wait {
    margin: 0;
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }
</style>
