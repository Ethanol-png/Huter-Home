<script lang="ts">
  import { Button } from '@huter/design-system';

  import { files, size } from '../../lib/pc/words';
  import { job } from './job.svelte';

  interface Props {
    count: number;
    bytes: number;
    /** What is ticked, if it isn't only files. */
    what?: string;
    /** The button's words. */
    action?: string;
    onmove: () => void;
    onagain: () => void;
    /** What the way back says. */
    again?: string;
    /** Why the last click here didn't work. */
    error?: string | null;
  }

  let { count, bytes, what, action = 'Move them away', onmove, onagain, again = 'Look again', error = null }: Props = $props();
</script>

<!-- Always in sight, with exactly what the click will do. -->
<div class="bar" role="group" aria-label="Your choice">
  {#if error}<p class="problem" role="alert">{error}</p>{/if}
  <p>
    <strong>{count === 0 ? 'Nothing ticked' : (what ?? `${files(count)}, ${size(bytes)}`)}</strong>
    <span>You can put them back for 7 days.</span>
  </p>
  <Button onclick={onagain} disabled={job.label !== null}>{again}</Button>
  <Button kind="primary" onclick={onmove} disabled={count === 0 || job.label !== null}>{action}</Button>
</div>

<style>
  .bar {
    position: sticky;
    /* Down to the edge of the window, so that nothing shows below it. */
    bottom: -24px;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-3);
    margin-top: var(--hu-space-4);
    padding: var(--hu-space-4);
    border: 1px solid var(--hu-border-strong);
    border-radius: var(--hu-radius-card);
    background: var(--hu-panel);
    box-shadow: 0 -8px 24px rgb(0 0 0 / 25%);
  }

  @media (max-width: 760px) {
    .bar {
      bottom: -16px;
    }
  }

  p {
    flex: 1 1 220px;
  }

  .problem {
    flex-basis: 100%;
  }

  strong {
    display: block;
    font: 700 1.125rem / 1.3 var(--hu-font-display);
    font-variant-numeric: tabular-nums;
  }

  span {
    color: var(--hu-text-2);
    font-size: var(--hu-size-14);
  }
</style>
