<script lang="ts">
  import { Button, StatusIcon } from '@huter/design-system';
  import type { Snippet } from 'svelte';

  import type { MovedView } from '../../lib/bindings/pc/MovedView';
  import { pc } from '../../lib/pc/api';
  import { day, files, size, splitPath, why } from '../../lib/pc/words';
  import { href } from '../../lib/route.svelte';
  import Confirm from './Confirm.svelte';

  interface Props {
    moved: MovedView;
    /** Goes back to the start of this part. */
    onagain: () => void;
    again?: string;
    /** What else was done, besides moving files. */
    children?: Snippet;
  }

  let { moved, onagain, again = 'Look again', children }: Props = $props();

  const WEEK = 7 * 86_400_000;

  let after = $state<string | null>(null);
  let error = $state<string | null>(null);
  let busy = $state(false);

  async function act(work: () => Promise<string>) {
    busy = true;
    error = null;
    try {
      after = await work();
    } catch (reason) {
      error = String(reason);
    } finally {
      busy = false;
    }
  }

  const undo = (batch: string) =>
    act(async () => {
      const back = await (await pc()).heldRestore(batch, false);
      const rest = back.left_alone > 0 ? ` ${files(back.left_alone)} couldn't go back and are still in the undo history.` : '';
      return `${files(back.files)} put back.${rest}`;
    });

  const free = (batch: string) =>
    act(async () => `${size(await (await pc()).heldDelete(batch))} of space is free now.`);
</script>

<section>
  {#if after}
    <h2><StatusIcon status="good" size={24} />{after}</h2>
  {:else if moved.batch === null && children}
    <h2><StatusIcon status="good" size={24} />Cleared up</h2>
  {:else if moved.batch === null}
    <h2><StatusIcon status="info" size={24} />Nothing was moved.</h2>
  {:else}
    {const batch = $derived(moved.batch)}
    <h2><StatusIcon status="good" size={24} />{moved.bytes > 0 ? size(moved.bytes) : files(moved.files)} moved out of the way</h2>
    <p>
      {files(moved.files)} {moved.files === 1 ? 'waits' : 'wait'} in the <a href={href('undo')}>undo history</a> until {day(Date.now() + WEEK)}. After that,
      Hüter deletes what is left there and the space is free.
      {#if moved.stopped}You stopped before the end, so the rest stayed where it was.{/if}
    </p>
    <div class="actions">
      <Button icon="undo" onclick={() => undo(batch)} disabled={busy}>Put them back</Button>
      <Confirm
        action="Free the space now"
        warning="This deletes {files(moved.files)} for good. It can't be undone."
        confirm="Delete for good"
        onconfirm={() => free(batch)}
        disabled={busy}
      />
    </div>
  {/if}
  {#if error}<p role="alert">{error}</p>{/if}
  {@render children?.()}

  {#if moved.left_alone > 0}
    <details>
      <summary>{files(moved.left_alone)} left alone</summary>
      <ul>
        {#each moved.examples as { path, reason } (path)}
          <li><strong>{splitPath(path).name}</strong> <span>{why(reason)}</span></li>
        {/each}
      </ul>
      {#if moved.left_alone > moved.examples.length}<p>And {files(moved.left_alone - moved.examples.length)} more.</p>{/if}
    </details>
  {/if}
  <Button kind="quiet" onclick={onagain}>{again}</Button>
</section>

<style>
  section {
    display: grid;
    justify-items: start;
    gap: var(--hu-space-4);
    padding: var(--hu-space-6);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  h2 {
    display: flex;
    align-items: center;
    gap: var(--hu-space-3);
    font: 700 1.25rem / 1.3 var(--hu-font-display);
  }

  p {
    max-width: 62ch;
    color: var(--hu-text-2);
  }

  a {
    color: var(--hu-accent-text);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-3);
  }

  summary {
    cursor: pointer;
  }

  li {
    margin-top: var(--hu-space-2);
    font-size: var(--hu-size-14);
    overflow-wrap: anywhere;
  }

  li span {
    color: var(--hu-text-2);
  }
</style>
