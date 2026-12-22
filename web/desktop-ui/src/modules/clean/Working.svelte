<script lang="ts">
  import { Button } from '@huter/design-system';

  import { files, size } from '../../lib/pc/words';
  import { job } from './job.svelte';

  interface Props {
    /** What has been done so far, for jobs that don't count files and bytes. */
    detail?: string | null;
  }

  let { detail = null }: Props = $props();

  const share = $derived.by(() => {
    const { bytes = 0, total_bytes: total = null } = job.progress ?? {};
    return total === null || total === 0 ? null : Math.min(100, (bytes / total) * 100);
  });
</script>

<!-- Without a known total the bar only moves. A made-up percentage would lie. -->
<section aria-busy="true">
  <h2>{job.label}</h2>
  <progress max="100" value={share ?? undefined} aria-label={job.label}></progress>
  <p>
    {#if job.stopping}
      Stopping.
    {:else if detail !== null}
      {detail}
    {:else if job.progress}
      {files(job.progress.files)}, {size(job.progress.bytes)}
    {:else}
      Starting.
    {/if}
  </p>
  <Button onclick={job.stop} disabled={job.stopping}>Stop</Button>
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
    color: var(--hu-text-2);
    font-variant-numeric: tabular-nums;
  }

  progress {
    width: 100%;
    height: 8px;
    border: 0;
    border-radius: var(--hu-radius-pill);
    overflow: hidden;
    background: var(--hu-chip);
    accent-color: var(--hu-accent);
  }

  progress::-webkit-progress-bar {
    background: var(--hu-chip);
  }

  progress::-webkit-progress-value {
    border-radius: var(--hu-radius-pill);
    background: var(--hu-accent);
    transition: width var(--hu-motion-calm) linear;
  }

  progress:indeterminate {
    appearance: none;
    background: linear-gradient(90deg, var(--hu-chip) 35%, var(--hu-accent) 50%, var(--hu-chip) 65%) 100% 0 / 300% 100%;
    animation: along 1.6s linear infinite;
  }

  progress:indeterminate::-webkit-progress-bar {
    background: transparent;
  }

  @keyframes along {
    to {
      background-position: 0 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    progress:indeterminate {
      background: var(--hu-chip);
      animation: none;
    }
  }
</style>
