<script lang="ts">
  import { StatusIcon, type StatusName } from '@huter/design-system';

  import type { DriveCard } from '../../lib/bindings/pc/DriveCard';
  import type { DriveHealth } from '../../lib/bindings/pc/DriveHealth';
  import type { DriveKind } from '../../lib/bindings/pc/DriveKind';
  import { number, size } from '../../lib/pc/words';
  import Facts from './Facts.svelte';
  import TemperatureChart from './TemperatureChart.svelte';

  let { drive }: { drive: DriveCard } = $props();

  const KINDS: Record<DriveKind, string> = {
    'nvme-ssd': 'NVMe SSD',
    'sata-ssd': 'SATA SSD',
    'hard-disk': 'Hard disk',
    usb: 'USB drive',
    other: 'Drive',
  };

  const HEALTH: Record<DriveHealth, { status: StatusName; title: string; means: string }> = {
    good: { status: 'good', title: 'Good', means: 'It reports no problem. Keep a backup anyway, because drives can fail without warning.' },
    'not-shared': {
      status: 'unknown',
      title: "This drive doesn't share its health data",
      means: "Drives in a USB case often hide it, so Hüter can't say how it is.",
    },
    watch: { status: 'attention', title: 'Watch it', means: 'It works, but shows signs of wear. Check that your backup is up to date.' },
    'replace-soon': {
      status: 'urgent',
      title: 'Replace it soon',
      means: 'It reports that something in it is failing. Back up your files now, then replace it.',
    },
  };

  const health = $derived(HEALTH[drive.health]);
  const wear = $derived(drive.wear);

  /** 4,200 hours says little. "175 days" is easier to picture. */
  const running = $derived(
    wear && (wear.hours_on < 48 ? `${number(wear.hours_on)} hours` : `${number(wear.hours_on / 24)} days in total`),
  );
  const readable = (percent: number) => `${number(percent)}%`;
</script>

<article>
  <header>
    <div>
      <h3>{drive.name || 'Unnamed drive'}</h3>
      <p>{KINDS[drive.kind]}, {size(drive.bytes)}</p>
    </div>
    <div class="health">
      <StatusIcon status={health.status} size={22} />
      <strong>{health.title}</strong>
    </div>
  </header>
  <p>{health.means}</p>

  <Facts
    facts={[
      ['Rated life used', wear && readable(wear.used)],
      ['Temperature now', drive.temperature === null ? null : `${drive.temperature} °C`],
      ['Running for', running],
      ['Written in total', wear && size(wear.written_bytes)],
      ['Spare blocks left', wear && readable(wear.spare)],
      ['Reading errors', wear && number(wear.media_errors)],
      ['Kept fast by Windows (TRIM)', drive.trim === null ? null : drive.trim ? 'Yes' : 'No, it is switched off'],
    ]}
  />

  {#if drive.volumes.length > 0}
    <ul>
      {#each drive.volumes as volume (volume.name)}
        {const used = $derived(volume.bytes > 0 ? (1 - volume.free / volume.bytes) * 100 : 0)}
        <li>
          <strong>{volume.name}</strong>
          <span class="bar" aria-hidden="true"><span style:width="{used}%"></span></span>
          <span>
            {size(volume.free)} free of {size(volume.bytes)}{#if volume.encrypted !== null}, {volume.encrypted
                ? 'encrypted'
                : 'not encrypted'}{/if}
          </span>
          {#if volume.needs_repair}
            <p class="repair">
              <StatusIcon status="attention" size={18} />
              Windows found damage in the file system. Right-click the drive in Explorer, then Properties, Tools, Check.
            </p>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}

  <TemperatureChart days={drive.history} />
</article>

<style>
  article {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--hu-space-4);
    padding: var(--hu-space-5);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  header {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: var(--hu-space-2) var(--hu-space-5);
  }

  h3 {
    font: 700 1.125rem / 1.35 var(--hu-font-display);
    overflow-wrap: anywhere;
  }

  p {
    max-width: 68ch;
    color: var(--hu-text-2);
  }

  header p {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }

  .health {
    display: flex;
    align-items: center;
    gap: var(--hu-space-2);
  }

  ul {
    display: grid;
    gap: var(--hu-space-3);
    padding-top: var(--hu-space-4);
    border-top: 1px solid var(--hu-border);
  }

  li {
    display: grid;
    grid-template-columns: 2.5em minmax(60px, 1fr) auto;
    align-items: center;
    gap: var(--hu-space-2) var(--hu-space-3);
  }

  .bar {
    height: 8px;
    border-radius: var(--hu-radius-pill);
    overflow: hidden;
    background: var(--hu-chip);
  }

  .bar span {
    display: block;
    height: 100%;
    border-radius: var(--hu-radius-pill);
    background: var(--hu-info);
  }

  .repair {
    display: flex;
    grid-column: 1 / -1;
    gap: var(--hu-space-2);
  }

  @media (max-width: 640px) {
    li {
      grid-template-columns: 2.5em 1fr;
    }

    li > span:nth-of-type(2) {
      grid-column: 1 / -1;
    }
  }
</style>
