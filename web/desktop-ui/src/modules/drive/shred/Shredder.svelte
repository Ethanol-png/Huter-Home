<!-- Overwrites files and deletes them, after showing exactly which ones. -->
<script lang="ts">
  import { Button } from '@huter/design-system';

  import Card from '../Card.svelte';
  import Note from '../Note.svelte';
  import { problem, size } from '../api';
  import type { Said } from '../backup/words';
  import { files } from '../backup/words';
  import { shredApi, type Offer, type Shredded } from './api';

  /** Lines shown of a long list. */
  const SHOWN = 8;

  const id = $props.id();
  let offer = $state.raw<Offer>();
  let progress = $state.raw<{ done: number; total: number }>();
  let busy = $state(false);
  let said = $state.raw<Said>();

  async function pick(folder: boolean) {
    said = undefined;
    try {
      offer = (await (await shredApi()).pick(folder)) ?? offer;
    } catch (thrown) {
      offer = undefined;
      said = { status: 'attention', text: problem(thrown).text };
    }
  }

  function after({ shredded, failed, stopped }: Shredded): Said {
    const done = `${files(shredded)} overwritten and deleted.`;
    const more = failed.slice(0, 20).map(([path, why]) => `${path}: ${why}`);
    if (failed.length > more.length) more.push(`And ${failed.length - more.length} more`);
    if (failed.length) return { status: 'attention', text: `${done} ${files(failed.length)} couldn't be shredded:`, more };
    return stopped ? { status: 'info', text: `Stopped. ${done} The rest is untouched.` } : { status: 'good', text: done };
  }

  async function run() {
    if (!offer) return;
    const { number, bytes } = offer;
    busy = true;
    progress = { done: 0, total: bytes };
    try {
      said = after(await (await shredApi()).run(number, (now) => (progress = now)));
    } catch (thrown) {
      said = { status: 'attention', text: problem(thrown).text };
    }
    offer = undefined;
    busy = false;
  }

  const stop = async () => (await shredApi()).stop();
</script>

<Card title="File shredder">
  <p>
    Overwrites files with random data and then deletes them, so that recovery software can't bring them back. Copies elsewhere,
    such as in backups, cloud storage or Windows restore points, aren't touched.
  </p>
  {#if said}
    <Note status={said.status}>
      {said.text}
      {#each said.more ?? [] as line (line)}<br />{line}{/each}
    </Note>
  {/if}
  {#if busy && progress}
    <div class="box">
      <p {id} role="status">Shredding…</p>
      <progress aria-labelledby={id} max={Math.max(1, progress.total)} value={progress.done}></progress>
      <p class="hint">{size(progress.done)} of {size(progress.total)}</p>
      <div><Button onclick={stop}>Stop</Button></div>
    </div>
  {:else if offer}
    <div class="box">
      <h3>{offer.files ? `${files(offer.files)}, ${size(offer.bytes)}` : 'Nothing here can be shredded'}</h3>
      <ul>
        {#each offer.first.slice(0, SHOWN) as path (path)}<li>{path}</li>{/each}
        {#if offer.files > SHOWN}<li class="hint">And {(offer.files - SHOWN).toLocaleString('en')} more</li>{/if}
      </ul>
      {#if offer.skipped}
        <p class="hint">Left alone:</p>
        <ul class="hint">
          {#each offer.first_skipped.slice(0, SHOWN) as [path, why] (path)}<li>{path}: {why}</li>{/each}
          {#if offer.skipped > SHOWN}<li>And {(offer.skipped - SHOWN).toLocaleString('en')} more</li>{/if}
        </ul>
      {/if}
      {#if offer.files}
        {#if offer.kind === 'flash'}
          <Note status="attention">
            This is a USB stick or SSD. They write new data in a new place, so the old content can stay in a part of the drive
            that programs can't reach. Shredding helps, but can't be guaranteed here. For private files, use an encrypted drive
            from the start.
          </Note>
        {:else if offer.kind === 'unknown'}
          <Note status="attention">
            Hüter can't tell what kind of drive this is. On USB sticks and SSDs, overwriting can't be guaranteed to remove the
            old content. For private files, use an encrypted drive from the start.
          </Note>
        {:else}
          <Note status="info">This looks like a hard disk, where overwriting once is enough.</Note>
        {/if}
        <p>This can't be undone, and the files don't go to the Recycle Bin.</p>
      {/if}
      <div class="buttons">
        {#if offer.files}
          <Button kind="danger" onclick={run}>Shred {files(offer.files)} for good</Button>
          <Button onclick={() => (offer = undefined)}>Keep {offer.files === 1 ? 'it' : 'them'}</Button>
        {:else}
          <Button onclick={() => (offer = undefined)}>Close</Button>
        {/if}
      </div>
    </div>
  {:else}
    <div class="buttons">
      <Button onclick={() => pick(false)}>Pick files to shred</Button>
      <Button onclick={() => pick(true)}>Pick a folder to shred</Button>
    </div>
  {/if}
</Card>

<style>
  p {
    color: var(--hu-text-2);
  }

  h3 {
    font: 700 1rem / 1.35 var(--hu-font-display);
  }

  .box {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--hu-space-3);
    padding: var(--hu-space-4);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-control);
    background: var(--hu-panel);
  }

  li {
    overflow-wrap: anywhere;
  }

  .hint {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-3);
  }

  progress {
    width: 100%;
    height: 8px;
    accent-color: var(--hu-accent);
  }
</style>
