<!-- The health report: shown in full, from the app's structured data, before it
     can be saved. -->
<script lang="ts">
  import { Button } from '@huter/design-system';

  import type { HealthReport } from '../../lib/bindings/trust/HealthReport';
  import { reveal } from '../../lib/reveal';
  import { trustApi } from './api';

  let report = $state.raw<HealthReport>();
  let busy = $state(false);
  let said = $state<string>();
  let error = $state<string>();

  async function run(action: () => Promise<void>) {
    busy = true;
    said = undefined;
    error = undefined;
    try {
      await action();
    } catch (thrown) {
      error = String(thrown);
    }
    busy = false;
  }

  const make = () =>
    run(async () => {
      report = await (await trustApi()).health();
    });
  const save = () =>
    run(async () => {
      if (await (await trustApi()).saveHealth()) said = 'Saved.';
    });
</script>

<section class="health" aria-labelledby="health">
  <h2 id="health">Health report</h2>
  <p>
    How this PC is doing, in plain words, as one page you can read, save and print. It holds the score, what each
    check concluded, the last scan and backup, and how many changes and events there were in the last 30 days.
  </p>
  <p>
    Hüter sends it nowhere and makes it only when you ask. To make it, Hüter runs the same checks as the overview.
  </p>
  <div class="buttons">
    <Button onclick={make} disabled={busy}>Make the health report</Button>
    {#if report}<Button onclick={save} disabled={busy}>Save it as a web page</Button>{/if}
  </div>
  <p role="status">{busy ? 'Working…' : (said ?? '')}</p>
  {#if error}<p role="alert" {@attach reveal}>{error}</p>{/if}

  {#if report}
    <section class="report" aria-labelledby="health-title">
      <h3 id="health-title">{report.title}</h3>
      <p>Made on {report.date}</p>
      <p class="warning">{report.warning}</p>
      {#each report.sections as part (part.heading)}
        <h4>{part.heading}</h4>
        {#each part.notes as note (note)}<p>{note}</p>{/each}
        {#if part.lines.length > 0}
          <ul>
            {#each part.lines as line, index (index)}
              <li><strong>{line.name}{line.detail ? ':' : ''}</strong> {line.detail}</li>
            {/each}
          </ul>
        {/if}
      {/each}
    </section>
  {/if}
</section>

<style>
  .health,
  .report {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--hu-space-3);
    overflow-wrap: anywhere;
  }

  .report {
    padding: var(--hu-space-4);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  h2 {
    font: 700 1.25rem / 1.35 var(--hu-font-display);
  }

  h3 {
    font: 700 1.125rem / 1.35 var(--hu-font-display);
  }

  h4 {
    margin-top: var(--hu-space-3);
    font: 700 1rem / 1.35 var(--hu-font-display);
  }

  p {
    color: var(--hu-text-2);
  }

  .warning {
    color: var(--hu-text);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-3);
  }

  ul {
    display: grid;
    gap: var(--hu-space-2);
  }
</style>
