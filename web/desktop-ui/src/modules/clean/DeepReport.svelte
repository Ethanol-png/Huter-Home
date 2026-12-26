<script lang="ts">
  import { Button } from '@huter/design-system';

  import { files, moment, number, size } from '../../lib/pc/words';
  import { reveal } from '../../lib/reveal';
  import { href } from '../../lib/route.svelte';
  import { outcome, stepNames } from './deep-words';
  import { deep } from './deep.svelte';
  import Verdict from './Verdict.svelte';

  const report = $derived(deep.report);
  const wayBack = $derived((report?.batches.length ?? 0) + (report?.changes.length ?? 0) > 0);
  const quarantined = $derived(report?.rows.some((row) => row.step === 'threats' && row.count > 0) ?? false);
</script>

{#if report}
  <section>
    <h2>
      <Verdict status="good" />
      {#if report.bytes > 0}{size(report.bytes)} cleared{:else}Deep Clean finished{/if}
    </h2>
    <p>
      {moment(report.at)}.
      {#if report.stopped}You stopped before the end, so the rest stayed as it was.{/if}
    </p>
    {#if report.score_before !== null && report.score_after !== null}
      <p>Health score: {number(report.score_before)} before, {number(report.score_after)} after.</p>
    {/if}
    <!-- The score can stay the same although things were fixed, so this says what did change. -->
    {#if report.left}
      {#if report.left.to_fix_before > 0}
        <p>
          Things that need fixing: {number(report.left.to_fix_before)} before, {number(report.left.to_fix_after)} after.
          {#if report.left.to_fix_after > 0}<a href={href('to-fix')}>See what is left</a>.{/if}
        </p>
      {/if}
      {#if report.left.unread > 0}
        <p>
          {number(report.left.unread)} of them couldn't be checked again, so Hüter can't say whether
          {report.left.unread === 1 ? 'it is' : 'they are'} fixed.
        </p>
      {/if}
      {#if report.left.urgent.length > 0 && report.score_before !== null && report.score_after !== null}
        <p>
          The score can't go above {number(report.left.cap)} while something is urgent. Still urgent:
          {report.left.urgent.join('; ')}.
        </p>
      {/if}
    {/if}

    <ul aria-label="Steps">
      {#each report.rows as row (row.step)}
        <li>
          <strong>{stepNames[row.step]}</strong>
          <span>{outcome(row, false)}</span>
        </li>
      {/each}
    </ul>

    {#if report.notes.length > 0}
      <h3>Found along the way</h3>
      <ul aria-label="Found along the way">
        {#each report.notes as note, index (index)}
          <li><strong>{note}</strong></li>
        {/each}
      </ul>
    {/if}

    {#if report.after_restart.length > 0}
      <h3>Restart to finish</h3>
      <ul aria-label="Restart to finish">
        {#each report.after_restart as title, index (index)}
          <li><strong>{title}</strong></li>
        {/each}
      </ul>
    {/if}

    {#if report.failed.length > 0}
      <h3>Didn't work</h3>
      <ul aria-label="Didn't work">
        {#each report.failed as failed, index (index)}
          <li>
            <strong>{failed.title}</strong>
            <span>{failed.reason}</span>
          </li>
        {/each}
      </ul>
    {/if}

    {#if quarantined}
      <p>
        Quarantined files stay there, also with “Undo all”. You can bring one back from
        <a href={href('scan')}>Scan &amp; remove</a>.
      </p>
    {/if}

    {#if report.left_alone > 0}
      <p>Left alone: {number(report.left_alone)}. Hüter skips what an app is using and what changed after the scan.</p>
    {/if}

    {#if deep.undone}
      <p role="status">
        {#if deep.undone.files > 0 || deep.undone.settings === 0}{files(deep.undone.files)} put back.{/if}
        {#if deep.undone.settings > 0}
          {number(deep.undone.settings)}
          {deep.undone.settings === 1 ? 'setting is' : 'settings are'} as before.
        {/if}
        {#if deep.undone.left > 0}
          {number(deep.undone.left)} couldn't be. Look in the <a href={href('undo')}>undo history</a>.
        {/if}
      </p>
    {:else if wayBack}
      <p>
        {#if report.batches.length > 0}
          What was moved waits in the <a href={href('undo')}>undo history</a> for 7 days.
        {:else}
          Each change can be switched back in the <a href={href('undo')}>undo history</a>.
        {/if}
        Updates, Windows' own clean-up and an emptied recycle bin can't come back.
      </p>
    {/if}

    {#if deep.error && deep.at === 'undo'}<p role="alert" {@attach reveal}>{deep.error}</p>{/if}
    <div class="actions">
      {#if wayBack && !deep.undone}<Button icon="undo" onclick={deep.undoAll}>Undo all</Button>{/if}
      <Button kind="quiet" onclick={deep.home}>Done</Button>
    </div>
  </section>
{/if}

<style>
  section {
    display: grid;
    gap: var(--hu-space-3);
    padding: var(--hu-space-6);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  h3 {
    font: 600 1rem / 1.5 var(--hu-font-body);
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

  ul {
    border-top: 1px solid var(--hu-border);
  }

  li {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: var(--hu-space-1) var(--hu-space-4);
    padding: var(--hu-space-3) 0;
    border-bottom: 1px solid var(--hu-border);
    font-size: var(--hu-size-14);
  }

  li strong {
    font-weight: 600;
  }

  li span {
    color: var(--hu-text-2);
    font-variant-numeric: tabular-nums;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-3);
  }
</style>
