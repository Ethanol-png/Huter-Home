<script lang="ts">
  import { Button, Pill } from '@huter/design-system';

  import type { ScanReport } from '../../lib/bindings/scan/ScanReport';
  import { files, number, size } from '../../lib/pc/words';
  import { engines, kindOf, kinds, notChecked } from '../../lib/scan/words';
  import FileName from '../clean/FileName.svelte';
  import { job } from '../clean/job.svelte';
  import Tick from '../clean/Tick.svelte';
  import Verdict from '../clean/Verdict.svelte';
  import { scan } from './store.svelte';

  let { report }: { report: ScanReport } = $props();

  const DEFENDER = {
    asking: 'Microsoft Defender is looking at it.',
    'nothing-found': 'Microsoft Defender found nothing in it. That makes a mistake more likely, but is no proof.',
    'found-something': 'Microsoft Defender flags it too.',
    'no-answer': "Microsoft Defender didn't give an answer.",
  } as const;

  const title = $derived.by(() => {
    if (scan.open.length > 0) return `${files(scan.open.length)} to look at`;
    if (report.found.length > 0) return 'Everything found is dealt with';
    return report.stopped ? 'Nothing found before you stopped' : 'Nothing harmful found';
  });
  const status = $derived(scan.open.length > 0 ? 'urgent' : report.stopped ? 'info' : 'good');
</script>

<section>
  <h2><Verdict {status} />{title}</h2>
  <p>
    {files(report.checked)} checked in {number(report.seconds)} seconds.
    {#if report.stopped}The scan was stopped, so it can't say anything about the rest.{/if}
    {#if status === 'good'}A scan only finds what is already known, so stay careful with files you didn't expect.{/if}
  </p>
  {#if report.not_checked_total > 0}
    <details>
      <summary>{files(report.not_checked_total)} not fully checked</summary>
      <ul class="skipped">
        {#each report.not_checked as { path, why } (path)}
          <li>{path} <span>{notChecked[why]}</span></li>
        {/each}
        {#if report.not_checked_total > report.not_checked.length}
          <li>And {files(report.not_checked_total - report.not_checked.length)} more.</li>
        {/if}
      </ul>
    </details>
  {/if}
  {#if scan.open.length === 0}<Button onclick={scan.again}>Scan something else</Button>{/if}
</section>

{#if scan.open.length > 0}
  <ul class="found" aria-label="Found files">
    {#each scan.open as file (file.id)}
      {const kind = $derived(kinds[kindOf(file)])}
      {const answer = $derived(scan.defender.get(file.id))}
      <li>
        <Tick
          checked={scan.ticks.has(file.id)}
          label={file.path}
          onchange={(checked) => (checked ? scan.ticks.add(file.id) : scan.ticks.delete(file.id))}
        />
        <div>
          <FileName path={file.path} />
          <p><Pill>{kind.label}</Pill> {kind.means}</p>
          {#if file.probably_mistaken}
            <p><strong>Probably a mistake.</strong> The same rule flagged many other files, so the rule is likely wrong.</p>
          {/if}
          {#if scan.failed.has(file.id)}<p role="alert">{scan.failed.get(file.id)}</p>{/if}
          {#if answer}<p role="status">{DEFENDER[answer]}</p>{/if}
          <details>
            <summary>Why it was found</summary>
            <ul>
              {#each file.detections as { engine, rule, author } (engine + rule)}
                <li>{engines[engine]}: <code>{rule}</code>{author ? `, by ${author}` : ''}</li>
              {/each}
              <li>Fingerprint (SHA-256): <code>{file.sha256}</code></li>
            </ul>
          </details>
          <div class="actions">
            {#if scan.setup?.defender}
              <Button onclick={() => scan.askDefender(file)} disabled={answer === 'asking'}>Ask Defender too</Button>
            {/if}
            <Button kind="quiet" onclick={() => scan.allow(file)} disabled={scan.busy}>This file is fine</Button>
          </div>
        </div>
        <span class="size">{size(file.bytes)}</span>
      </li>
    {/each}
  </ul>

  <!-- It stays in sight, so it is also where the last click is answered. -->
  <div class="bar" role="group" aria-label="Your choice">
    {#if scan.error}<p class="said" role="alert">{scan.error}</p>{/if}
    {#if scan.message}<p class="said" role="status">{scan.message}</p>{/if}
    <p>
      <strong>{scan.ticks.size === 0 ? 'Nothing ticked' : `${files(scan.ticks.size)}, ${size(scan.bytes)}`}</strong>
      <span>Quarantine keeps files encrypted, so they can't run. You can bring them back.</span>
    </p>
    <Button onclick={scan.again} disabled={job.label !== null}>Leave them and go back</Button>
    <Button kind="primary" onclick={scan.quarantine} disabled={scan.ticks.size === 0 || job.label !== null}>
      Move to quarantine
    </Button>
  </div>
{/if}

<style>
  section {
    display: grid;
    justify-items: start;
    gap: var(--hu-space-3);
    padding: var(--hu-space-5);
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
    max-width: 68ch;
    color: var(--hu-text-2);
  }

  p strong {
    color: var(--hu-text);
  }

  details {
    max-width: 100%;
    font-size: var(--hu-size-14);
  }

  summary {
    cursor: pointer;
  }

  details li {
    margin-top: var(--hu-space-2);
    overflow-wrap: anywhere;
  }

  .skipped {
    max-height: 260px;
    overflow-y: auto;
  }

  .skipped span {
    color: var(--hu-text-2);
  }

  .found {
    margin-top: var(--hu-space-4);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  .found > li {
    display: flex;
    gap: var(--hu-space-4);
    padding: var(--hu-space-4) var(--hu-space-5);
  }

  /* What was found comes in one file after the other. */
  @media (prefers-reduced-motion: no-preference) {
    .found > li {
      animation: in var(--hu-motion-calm) ease-out backwards;
      animation-delay: 250ms;
    }

    .found > li:nth-child(2) {
      animation-delay: 330ms;
    }

    .found > li:nth-child(3) {
      animation-delay: 410ms;
    }

    .found > li:nth-child(n + 4) {
      animation-delay: 490ms;
    }
  }

  @keyframes in {
    from {
      opacity: 0;
      translate: -24px 0;
    }
  }

  .found > li + li {
    border-top: 1px solid var(--hu-border);
  }

  .found > li > div {
    display: grid;
    flex: 1;
    gap: var(--hu-space-2);
    min-width: 0;
  }

  .size {
    flex: none;
    font-variant-numeric: tabular-nums;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-3);
  }

  /* Always in sight, with exactly what the click will do. */
  .bar {
    position: sticky;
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

  .bar p {
    flex: 1 1 220px;
  }

  .bar .said {
    flex-basis: 100%;
    color: var(--hu-text);
  }

  .bar strong {
    display: block;
    font: 700 1.125rem / 1.3 var(--hu-font-display);
    font-variant-numeric: tabular-nums;
  }

  .bar span {
    font-size: var(--hu-size-14);
  }

  @media (max-width: 760px) {
    .bar {
      bottom: -16px;
    }
  }
</style>
