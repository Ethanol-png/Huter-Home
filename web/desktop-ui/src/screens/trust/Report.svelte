<!-- The support report: shown in full before it can be saved. -->
<script lang="ts">
  import { Button } from '@huter/design-system';

  import { trustApi } from './api';

  let report = $state<string>();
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

  const write = () =>
    run(async () => {
      report = await (await trustApi()).report();
    });
  const save = () =>
    run(async () => {
      if (await (await trustApi()).saveReport()) said = 'Saved.';
    });
</script>

<section aria-labelledby="report">
  <h2 id="report">Support report</h2>
  <p>
    For whoever helps you with this PC. It holds the versions of Hüter, Windows and the threat data, the kind of
    processor, whether the service answers and watching is on, and the name and result of each check. It leaves
    out what the checks saw, and every path, device name and network name.
  </p>
  <p>Hüter sends it nowhere. To write it, Hüter runs the same checks as the overview.</p>
  <div><Button onclick={write} disabled={busy}>Write the report</Button></div>
  <p role="status">{busy ? 'Working…' : (said ?? '')}</p>
  {#if error}<p role="alert">{error}</p>{/if}
  {#if report}
    <h3>This is all of it</h3>
    <pre>{report}</pre>
    <div><Button onclick={save} disabled={busy}>Save it to a file</Button></div>
  {/if}
</section>

<style>
  section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--hu-space-3);
  }

  h2 {
    font: 700 1.25rem / 1.35 var(--hu-font-display);
  }

  h3 {
    font: 700 1rem / 1.35 var(--hu-font-display);
  }

  p {
    color: var(--hu-text-2);
  }

  pre {
    padding: var(--hu-space-4);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
