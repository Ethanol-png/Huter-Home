<script lang="ts">
  import { Button, StatusIcon } from '@huter/design-system';
  import { onMount } from 'svelte';

  import type { SpeedPart } from '../../lib/bindings/pc/SpeedPart';
  import type { SpeedRun } from '../../lib/bindings/pc/SpeedRun';
  import type { SpeedView } from '../../lib/bindings/pc/SpeedView';
  import { dashboard } from '../../lib/dashboard.svelte';
  import { pc } from '../../lib/pc/api';
  import { moment, number } from '../../lib/pc/words';
  import { reveal } from '../../lib/reveal';
  import Confirm from './Confirm.svelte';
  import { job } from './job.svelte';
  import Start from './Start.svelte';

  let results = $state.raw<SpeedView | null>(null);
  let part = $state.raw<SpeedPart | null>(null);
  let testing = $state(false);
  let error = $state<string | null>(null);

  async function act(work: () => Promise<SpeedView>) {
    error = null;
    try {
      results = await work();
    } catch (reason) {
      error = String(reason);
    }
  }

  onMount(() => act(async () => (await pc()).speedResults()));

  async function test() {
    testing = true;
    await act(async () => {
      const api = await pc();
      return job.run('Testing the speed of this PC', () => api.speedTest((next) => (part = next)));
    });
    testing = false;
    part = null;
    void dashboard.refresh();
  }

  const forget = () => act(async () => (await pc()).speedForget());

  const doing = $derived.by(() => {
    if (job.stopping) return 'Stopping.';
    switch (part?.part) {
      case 'processor':
        return 'Testing the processor. This takes about 40 seconds.';
      case 'memory':
        return 'Testing the memory.';
      case 'drive':
        return `Testing drive ${part.volume}. The test file goes away by itself.`;
      default:
        return 'Starting.';
    }
  });

  const latest = $derived(results?.runs.at(-1));
  const before = $derived(results?.runs.slice(-6, -1) ?? []);

  interface Row {
    label: string;
    value: string;
    /** In percent. Above zero means faster than usual. */
    change: number | null;
  }

  function row(label: string, unit: string, of: (run: SpeedRun) => number | undefined, digits = 0): Row {
    const now = latest ? (of(latest) ?? 0) : 0;
    const past = before.flatMap((run) => of(run) ?? []).toSorted((a, b) => a - b);
    const usual = past[Math.floor(past.length / 2)];
    return {
      label,
      value: `${number(now, digits)} ${unit}`,
      change: usual ? ((now - usual) / usual) * 100 : null,
    };
  }

  const rows = $derived<Row[]>([
    row('Processor, one core', 'points', (run) => run.cpu.one_core / 100),
    row('Processor, all cores', 'points', (run) => run.cpu.all_cores / 100),
    row('Memory', 'GB per second', (run) => run.memory.read_gb_per_s, 1),
    ...(latest?.disks ?? []).flatMap(({ volume }) => {
      const disk = (run: SpeedRun) => run.disks.find((other) => other.volume === volume);
      return [
        row(`Drive ${volume} reading`, 'MB per second', (run) => disk(run)?.read_mb_per_s),
        row(`Drive ${volume} writing`, 'MB per second', (run) => disk(run)?.write_mb_per_s),
        row(`Drive ${volume} small reads`, 'per second', (run) => disk(run)?.random_reads_per_s),
      ];
    }),
  ]);

  function compared(change: number | null): string {
    if (change === null) return 'First result';
    if (Math.abs(change) < 5) return 'As usual';
    return `${number(Math.abs(change))}% ${change > 0 ? 'faster' : 'slower'}`;
  }
</script>

{#if error && (testing || !latest)}<p role="alert">{error}</p>{/if}

{#if testing}
  <section class="testing" aria-busy="true">
    <h2>Testing the speed of this PC</h2>
    <p role="status">{doing} Leave the PC alone until it is done, or the result will be off.</p>
    <Button onclick={job.stop} disabled={job.stopping}>Stop</Button>
  </section>
{:else if latest}
  {#each results?.slower ?? [] as slower (slower.part)}
    <p class="slower">
      <StatusIcon status="attention" size={20} />
      {slower.part} is {number(slower.loss)}% slower than usual on this PC.
    </p>
  {/each}
  <table>
    <caption>Last test: {moment(latest.at)}</caption>
    <thead>
      <tr><th scope="col">Part</th><th scope="col">Speed</th><th scope="col">Compared with this PC before</th></tr>
    </thead>
    <tbody>
      {#each rows as { label, value, change } (label)}
        <tr><th scope="row">{label}</th><td>{value}</td><td>{compared(change)}</td></tr>
      {/each}
    </tbody>
  </table>
  {#if latest.cpu.lost_when_hot >= 15}
    <p>The processor lost {number(latest.cpu.lost_when_hot)}% of its speed during the test, most likely because it got hot. Dust in the fan is a common reason.</p>
  {/if}
  {#each results?.not_tested ?? [] as drive (drive.volume)}
    <p>Drive {drive.volume} wasn't tested: {drive.reason}.</p>
  {/each}
  <p>
    {results?.runs.length === 1 ? 'One result is' : `${results?.runs.length} results are`} kept on this PC. Hüter never compares
    you with other people and sends nothing anywhere.
  </p>
  {#if error}<p role="alert" {@attach reveal}>{error}</p>{/if}
  <div class="actions">
    <Button kind="primary" onclick={test} disabled={job.label !== null}>Test again</Button>
    <Confirm
      action="Forget the results"
      warning="This deletes all earlier results. The next test starts from zero."
      confirm="Delete the results"
      onconfirm={forget}
      disabled={job.label !== null}
    />
  </div>
{:else if results}
  <Start
    title="Is this PC getting slower?"
    text="Tests the processor, the memory and each healthy drive, which takes a minute or two. Later tests are compared with this one. The results stay on this PC."
    action="Start the test"
    onstart={test}
  />
{/if}

<style>
  p {
    max-width: 68ch;
    margin-bottom: var(--hu-space-4);
    color: var(--hu-text-2);
  }

  .testing {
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

  .slower {
    display: flex;
    align-items: center;
    gap: var(--hu-space-2);
    color: var(--hu-text);
  }

  table {
    width: 100%;
    margin-bottom: var(--hu-space-4);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    border-spacing: 0;
    background: var(--hu-card);
    font-variant-numeric: tabular-nums;
  }

  caption {
    padding-bottom: var(--hu-space-3);
    font: 700 1.125rem / 1.35 var(--hu-font-display);
    text-align: left;
  }

  th,
  td {
    padding: 10px var(--hu-space-5);
    border-top: 1px solid var(--hu-border);
    text-align: left;
  }

  @media (max-width: 760px) {
    th,
    td {
      padding-inline: var(--hu-space-2);
      overflow-wrap: anywhere;
      hyphens: auto;
    }
  }

  thead th {
    border-top: 0;
    color: var(--hu-text-3);
    font: 600 0.8125rem / 1.4 var(--hu-font-body);
  }

  tbody th {
    font-weight: 600;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-3);
  }
</style>
