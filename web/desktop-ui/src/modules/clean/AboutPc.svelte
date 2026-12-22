<script lang="ts">
  import { Button } from '@huter/design-system';

  import type { About } from '../../lib/bindings/pc/About';
  import { pc } from '../../lib/pc/api';
  import { date, moment, size } from '../../lib/pc/words';
  import Facts from './Facts.svelte';

  let { about }: { about: About } = $props();

  let serial = $state<string | null>(null);

  async function showSerial() {
    try {
      serial = (await (await pc()).pcSerialNumber()) ?? 'This PC has none.';
    } catch (reason) {
      serial = String(reason);
    }
  }

  const join = (...parts: (string | null | undefined | false)[]) => parts.filter(Boolean).join(', ');
</script>

<article>
  <Facts
    facts={[
      ['Maker and model', [about.maker, about.model].filter(Boolean).join(' ')],
      ['Windows', join(about.windows, about.windows_version)],
      [
        'Processor',
        join(about.processor, about.cores !== null && `${about.cores} cores`, about.threads !== null && `${about.threads} threads`),
      ],
      ['Memory', join(about.memory_bytes !== null && size(about.memory_bytes), about.memory_kind)],
      ['Graphics', about.graphics.join(', ')],
      ['Mainboard', about.mainboard],
      ['Firmware', about.firmware],
      ['Windows set up on', about.installed_on && date(about.installed_on)],
      ['Running since', about.started_at && moment(about.started_at)],
      ['Serial number', serial],
    ]}
  />
  {#if serial === null}
    <Button kind="quiet" onclick={showSerial}>Show the serial number</Button>
    <p>Its maker asks for it in a warranty claim. Don't post it in public.</p>
  {/if}
</article>

<style>
  article {
    display: grid;
    justify-items: start;
    gap: var(--hu-space-3);
    padding: var(--hu-space-5);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  article > :global(dl) {
    width: 100%;
  }

  p {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }
</style>
