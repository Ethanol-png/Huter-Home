<script lang="ts">
  import { Button, Select, type SelectOption } from '@huter/design-system';
  import { onMount } from 'svelte';

  import { files, moment, number } from '../../lib/pc/words';
  import Start from '../clean/Start.svelte';
  import Tick from '../clean/Tick.svelte';
  import Working from '../clean/Working.svelte';
  import Results from './Results.svelte';
  import Sandbox from './Sandbox.svelte';
  import { scan } from './store.svelte';
  import Tiles from './Tiles.svelte';

  onMount(() => {
    if (!scan.scanning && !scan.report) void scan.load();
  });

  const options = $derived<SelectOption[]>([
    {
      value: 'quick',
      label: 'Quick scan',
      detail: 'Where unwanted programs usually hide, and everything that runs now.',
      tag: 'Recommended',
    },
    ...(scan.setup?.drives ?? []).map((drive) => ({
      value: drive,
      label: `Drive ${drive}`,
      detail: 'Everything on this drive. Takes much longer.',
    })),
    { value: 'folder', label: 'One folder', detail: 'You pick it next.' },
    { value: 'file', label: 'One file', detail: 'You pick it next.' },
  ]);

  /** While files are listed, the bar under them says how a click went. */
  const listed = $derived(!scan.scanning && scan.report !== null && scan.open.length > 0);

  const detail = $derived.by(() => {
    if (!scan.progress) return null;
    const { checked, found, place } = scan.progress;
    return `${files(checked)} checked, ${number(found)} found. ${place}`;
  });
</script>

{#if !listed}
  {#if scan.error}<p role="alert">{scan.error}</p>{/if}
  <p role="status" class={{ empty: !scan.message }}>{scan.message ?? ''}</p>
{/if}
<p role="status" class={{ empty: !scan.notice }}>{scan.notice ?? ''}</p>

{#if scan.scanning || scan.report}
  <Tiles settled={!scan.scanning} />
{/if}

{#if scan.scanning}
  <Working {detail} />
{:else if scan.report}
  <Results report={scan.report} />
{:else}
  <Start
    title="Look for malware and adware"
    text="Hüter compares files with known harmful ones, on this PC only. Nothing is uploaded, and nothing is moved until you say so. Microsoft Defender stays on."
    action="Start the scan"
    onstart={() => scan.start()}
  >
    <Select label="What to scan" {options} bind:value={scan.place} />
    {#if scan.setup?.clamav}
      <div class="clamav">
        <Tick checked={scan.withClamav} label="Use ClamAV too" onchange={(checked) => (scan.withClamav = checked)} />
        <span>Use ClamAV too. It is installed on this PC. The scan takes longer.</span>
      </div>
    {/if}
  </Start>

  {#if scan.setup}
    {const { last, allowed, rules_version } = $derived(scan.setup)}
    <p class="note">
      {#if last}
        Last scan: {moment(last.started)}, {files(last.checked)} checked{last.stopped ? ', stopped early' : ''}.
        {#if last.still_there > 0}
          <strong>{files(last.still_there)} it found {last.still_there === 1 ? 'is' : 'are'} still there. Scan again to deal with them.</strong>
        {/if}
      {:else}
        There was no scan yet.
      {/if}
      Threat data: version {rules_version}.
    </p>
    {#if allowed > 0}
      <div class="allowed">
        <p class="note">You said that {files(allowed)} {allowed === 1 ? 'is' : 'are'} fine, so scans don't report {allowed === 1 ? 'it' : 'them'}.</p>
        <Button kind="quiet" onclick={scan.forgetAllowed} disabled={scan.busy}>Report them again</Button>
      </div>
    {/if}
  {/if}
{/if}

{#if !scan.scanning && !scan.report}
  <Sandbox />
{/if}

<style>
  p {
    margin-bottom: var(--hu-space-4);
  }

  .empty {
    display: none;
  }

  .clamav {
    display: flex;
    gap: var(--hu-space-3);
    margin-top: var(--hu-space-4);
  }

  .note {
    max-width: 68ch;
    margin: var(--hu-space-4) 0 0;
    color: var(--hu-text-2);
    font-size: var(--hu-size-14);
  }

  .allowed {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--hu-space-3);
  }
</style>
