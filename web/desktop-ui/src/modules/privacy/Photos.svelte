<!-- Saves copies of pictures without the details hidden in them. -->
<script lang="ts">
  import { Button, Pill } from '@huter/design-system';

  import { privacyApi, why, type Detail, type Pictures, type Saved } from './api';

  const DETAILS: Record<Detail, string> = {
    location: 'Where it was taken',
    camera: 'Camera or phone',
    taken: 'When it was taken',
    software: 'Software used',
    text: 'Captions and names',
    preview: 'Small preview',
    attached: 'Extra picture or video',
    other: 'Other notes',
  };

  let list = $state.raw<Pictures>();
  let saved = $state.raw<Saved>();
  let progress = $state.raw<{ done: number; total: number }>();
  let error = $state<string>();

  async function pick() {
    error = undefined;
    saved = undefined;
    try {
      list = (await (await privacyApi()).pick()) ?? list;
    } catch (thrown) {
      error = why(thrown);
    }
  }

  async function clean(elsewhere: boolean) {
    if (!list) return;
    error = undefined;
    progress = { done: 0, total: list.files.length };
    try {
      const result = await (await privacyApi()).clean(list.number, elsewhere, (now) => (progress = now));
      // Closing the folder dialog leaves the list where it was.
      if (result) {
        saved = result;
        list = undefined;
      }
    } catch (thrown) {
      error = why(thrown);
      list = undefined;
    }
    progress = undefined;
  }

  const stop = async () => (await privacyApi()).stop();
  const attached = $derived(list?.files.some((file) => file.found.includes('attached')));
</script>

<div class="page">
  <p>
    Photos often say where and when they were taken, and with what. Hüter saves a copy without those details. Your originals
    aren't changed. It reads JPEG, PNG and WebP.
  </p>
  <div><Button onclick={pick} disabled={progress !== undefined}>Choose pictures</Button></div>
  {#if error}<p role="alert">{error}</p>{/if}

  {#if progress}
    <p role="status">Saving copies, {progress.done} of {progress.total} done</p>
    <div><Button onclick={stop}>Stop</Button></div>
  {:else if list}
    <section aria-label="Chosen pictures">
      <ul>
        {#each list.files as { path, found } (path)}
          <li>
            <span class="path">{path}</span>
            {#each found as detail (detail)}<Pill>{DETAILS[detail]}</Pill>{:else}<span>No details found</span>{/each}
          </li>
        {/each}
        {#each list.refused as [path, reason] (path)}
          <li><span class="path">{path}</span><span>{reason}. Nothing was changed.</span></li>
        {/each}
      </ul>
      {#if attached}
        <p>The extra picture or video, such as the clip of a motion photo, won't be in the copy.</p>
      {/if}
      {#if list.files.length > 0}
        <div class="buttons">
          <Button kind="primary" onclick={() => clean(false)}>Save cleaned copies</Button>
          <Button onclick={() => clean(true)}>Save to another folder</Button>
        </div>
      {/if}
    </section>
  {:else if saved}
    <section aria-label="Cleaned copies">
      <h2>{saved.saved.length === 1 ? '1 copy saved' : `${saved.saved.length} copies saved`}</h2>
      <ul>
        {#each saved.saved as path (path)}<li class="path">{path}</li>{/each}
        {#each saved.failed as [path, reason] (path)}<li><span class="path">{path}</span><span>Not saved: {reason}</span></li>{/each}
      </ul>
      {#if saved.stopped}<p>Stopped. The other pictures have no copy.</p>{/if}
      <p>
        Your originals still have their details, so share the copies. A file's name can still give away a date, and whatever you
        can see in a picture is still there.
      </p>
    </section>
  {/if}
</div>

<style>
  .page,
  section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--hu-space-4);
  }

  section {
    padding: var(--hu-space-5);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  p,
  span {
    color: var(--hu-text-2);
  }

  h2 {
    font: 700 1.0625rem / 1.35 var(--hu-font-display);
  }

  ul {
    display: grid;
    gap: var(--hu-space-3);
  }

  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px var(--hu-space-3);
  }

  .path {
    color: var(--hu-text);
    overflow-wrap: anywhere;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-3);
  }
</style>
