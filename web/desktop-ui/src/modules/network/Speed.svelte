<script lang="ts">
  import { onMount } from 'svelte';
  import { Button } from '@huter/design-system';

  import type { Every } from '../../lib/bindings/network/Every';
  import type { Outage } from '../../lib/bindings/network/Outage';
  import type { Progress } from '../../lib/bindings/network/Progress';
  import { reveal } from '../../lib/reveal';
  import Card from '../drive/Card.svelte';
  import Field from '../drive/Field.svelte';
  import Note from '../drive/Note.svelte';
  import type { NetworkApi, Speeds } from './api';
  import SpeedChart from './SpeedChart.svelte';
  import { GRADES, duration, sentence, speed, when } from './words';

  let { api }: { api: NetworkApi } = $props();

  let speeds = $state.raw<Speeds>();
  let outages = $state.raw<Outage[]>();
  let progress = $state.raw<Progress>();
  let running = $state(false);
  let error = $state('');
  /** Which control `error` came from, if it is one far down the screen. */
  let at = $state<'plan' | 'every' | 'forget'>();
  let planDown = $state('');
  let planUp = $state('');

  const STAGES = { delay: 'Measuring the delay', download: 'Downloading', upload: 'Uploading' };
  const last = $derived(speeds?.speeds.at(-1));
  const recent = $derived(speeds?.speeds.slice(-60) ?? []);
  const slow = $derived(!!last && !!speeds?.plan && last.download_mbps < speeds.plan.download_mbps * 0.7);

  function show(now: Speeds) {
    speeds = now;
    planDown = now.plan ? String(now.plan.download_mbps) : '';
    planUp = now.plan ? String(now.plan.upload_mbps) : '';
  }

  async function run(job: () => Promise<Speeds>, from?: 'plan' | 'every' | 'forget') {
    error = '';
    at = from;
    try {
      show(await job());
    } catch (thrown) {
      error = sentence(thrown);
    }
  }

  onMount(async () => {
    await run(() => api.speeds());
    try {
      outages = await api.outages();
    } catch (thrown) {
      error = sentence(thrown);
    }
  });

  async function test(agree: boolean) {
    running = true;
    progress = undefined;
    await run(() => api.testSpeed(agree, (now) => (progress = now)));
    running = false;
    progress = undefined;
  }

  function savePlan(event: SubmitEvent) {
    event.preventDefault();
    const [download_mbps, upload_mbps] = [Number(planDown.replace(',', '.')), Number(planUp.replace(',', '.'))];
    if (!planDown && !planUp) void run(() => api.setPlan(null), 'plan');
    else if (download_mbps > 0 && upload_mbps > 0) void run(() => api.setPlan({ download_mbps, upload_mbps }), 'plan');
    else {
      at = 'plan';
      error = 'Fill in both speeds as numbers, such as 100 and 40.';
    }
  }
</script>

{#snippet wentWrong(from: typeof at)}
  {#if error && at === from}<div {@attach reveal}><Note status="attention">{error}</Note></div>{/if}
{/snippet}

{#if error && !at}<Note status="attention">{error}</Note>{/if}

<Card title="Internet speed">
  {#if !speeds}
    {#if !error}<p role="status">Loading…</p>{/if}
  {:else if running}
    <div class="running">
      <p role="status">{progress ? STAGES[progress.stage] : 'Looking for the nearest test server'}…</p>
      <p class="number">{progress?.mbps ? speed(progress.mbps) : ' '}</p>
      <progress max="1" value={progress?.done ?? 0} aria-label="How far this part is"></progress>
      <div><Button onclick={() => api.stopSpeed()}>Stop</Button></div>
    </div>
  {:else}
    {#if last}
      <dl class="tiles">
        <div>
          <dt>Download</dt>
          <dd>{speed(last.download_mbps)}</dd>
        </div>
        <div>
          <dt>Upload</dt>
          <dd>{speed(last.upload_mbps)}</dd>
        </div>
        <div>
          <dt>Delay</dt>
          <dd>{Math.round(last.delay.ms)} ms</dd>
          <dd class="small">Varies by {last.delay.jitter_ms.toFixed(1)} ms</dd>
        </div>
        {#if last.grade}
          <div>
            <dt>When the line is busy</dt>
            <dd>Grade {last.grade}</dd>
            <dd class="small">{GRADES[last.grade]}</dd>
          </div>
        {/if}
      </dl>
      <p>Measured {when(last.at)} with the server in {last.place}. Other downloads and weak Wi-Fi make the result lower.</p>
      {#if slow}
        <Note status="info">
          That's well below your plan. Try again with a cable and nothing else running before you call your provider.
        </Note>
      {/if}
    {/if}
    {#if speeds.agreed}
      <div>
        <Button kind="primary" disabled={speeds.enough_for_today} onclick={() => test(false)}>Test the speed</Button>
      </div>
      {#if speeds.enough_for_today}<p>That's enough tests for today. M-Lab allows 40 a day, so that its free servers last for everybody.</p>{/if}
    {:else}
      <section class="ask" aria-labelledby="speed-ask">
        <h3 id="speed-ask">Before the first test</h3>
        <p>
          The test uses the free servers of M-Lab, a research project. <strong>M-Lab publishes every result together with your public IP address,</strong> for
          anyone to study. What is published can't be taken back. A test takes about 25 seconds and can use a lot of data on a fast line, so don't run it
          on a mobile connection with a limit.
        </p>
        <div><Button kind="primary" onclick={() => test(true)}>I agree, test the speed</Button></div>
      </section>
    {/if}
  {/if}
</Card>

{#if speeds}
  <Card title="Earlier tests">
    {#if recent.length}
      <div class="charts">
        <SpeedChart title="Download" points={recent.map((s) => ({ at: s.at, mbps: s.download_mbps }))} plan={speeds.plan?.download_mbps} />
        <SpeedChart title="Upload" points={recent.map((s) => ({ at: s.at, mbps: s.upload_mbps }))} plan={speeds.plan?.upload_mbps} />
      </div>
      <details>
        <summary>Show as a table</summary>
        <!-- Scrolls, so the keyboard has to reach it. -->
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <div class="scroll" role="region" aria-label="Earlier tests as a table" tabindex="0">
          <table>
            <thead><tr><th>When</th><th>Download</th><th>Upload</th><th>Delay</th><th>Busy grade</th></tr></thead>
            <tbody>
              {#each recent.toReversed() as s (s.at)}
                <tr>
                  <td>{when(s.at)}</td>
                  <td>{speed(s.download_mbps)}</td>
                  <td>{speed(s.upload_mbps)}</td>
                  <td>{Math.round(s.delay.ms)} ms</td>
                  <td>{s.grade ?? 'Not measured'}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      </details>
    {:else}
      <p>No tests yet.</p>
    {/if}
    <form onsubmit={savePlan}>
      <Field label="Download in your plan (Mbps)" bind:value={planDown} inputmode="decimal" />
      <Field label="Upload in your plan (Mbps)" bind:value={planUp} inputmode="decimal" />
      <Button type="submit">Save my plan</Button>
    </form>
    {@render wentWrong('plan')}
    {#if speeds.agreed}
      <label class="every">
        Test by itself while Hüter is open
        <select
          value={speeds.every ?? ''}
          onchange={(event) => run(() => api.setSchedule((event.currentTarget.value || null) as Every | null), 'every')}
        >
          <option value="">Never</option>
          <option value="day">Once a day</option>
          <option value="week">Once a week</option>
        </select>
      </label>
      {@render wentWrong('every')}
      <p class="small">Each of these tests uses data and is published by M-Lab, like one you start. Leave it off on a connection with a limit.</p>
    {/if}
    {#if speeds.speeds.length || speeds.agreed}
      <div>
        <Button kind="quiet" onclick={() => run(() => api.forgetSpeeds(), 'forget')}>Delete these results and take back my yes to M-Lab</Button>
      </div>
    {/if}
    {@render wentWrong('forget')}
  </Card>
{/if}

<Card title="When the internet was gone">
  {#if outages?.length}
    <ul>
      {#each outages as outage (outage.from)}
        <li>{when(outage.from)}, for {duration(outage.from, outage.until)}{outage.open ? ', and it still is' : ''}</li>
      {/each}
    </ul>
  {:else if outages}
    <p>No outage noted.</p>
  {/if}
  <p class="small">Noted while Hüter is open, by asking Windows every 20 seconds. Kept for half a year, on this PC only.</p>
</Card>

<style>
  p {
    color: var(--hu-text-2);
  }

  .running,
  .ask {
    display: grid;
    gap: var(--hu-space-3);
  }

  .ask {
    padding: var(--hu-space-4);
    border: 1.5px solid var(--hu-border-strong);
    border-radius: var(--hu-radius-control);
  }

  h3 {
    font: 700 1rem / 1.35 var(--hu-font-display);
  }

  .number {
    min-height: 1.1em;
    color: var(--hu-text);
    font: 900 var(--hu-size-44) / 1.1 var(--hu-font-display);
  }

  progress {
    width: 100%;
    accent-color: var(--hu-info);
  }

  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(170px, 100%), 1fr));
    gap: var(--hu-space-4);
  }

  dt {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }

  dd {
    font: 900 var(--hu-size-24) / 1.3 var(--hu-font-display);
  }

  .small {
    color: var(--hu-text-3);
    font: 400 var(--hu-size-14) / 1.4 var(--hu-font-body);
  }

  .charts {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(300px, 100%), 1fr));
    gap: var(--hu-space-5);
  }

  .scroll {
    max-height: 320px;
    overflow: auto;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--hu-size-14);
    font-variant-numeric: tabular-nums;
  }

  th,
  td {
    padding: 6px 12px 6px 0;
    border-bottom: 1px solid var(--hu-border);
    text-align: left;
  }

  summary {
    padding: 6px 0;
    cursor: pointer;
  }

  .every {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-3);
  }

  select {
    padding: 8px 12px;
    border: 1.5px solid var(--hu-border-strong);
    border-radius: var(--hu-radius-control);
    background: transparent;
    color: var(--hu-text);
    font: inherit;
  }

  form {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    gap: var(--hu-space-4);
  }
</style>
