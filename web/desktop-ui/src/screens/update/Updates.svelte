<!-- A newer version of Hüter: look, and install only after a click. -->
<script lang="ts">
  import { Button } from '@huter/design-system';

  import { updateApi } from '../../lib/update/api';
  import { update } from '../../lib/update/store.svelte';

  let busy = $state<'looking' | 'downloading'>();
  let done = $state(0);
  let said = $state<string>();
  let error = $state<string>();

  const megabytes = (bytes: number) => `${Math.ceil(bytes / 1_000_000)} MB`;
  const words = (thrown: unknown) => (thrown as { text?: string }).text ?? String(thrown);

  async function run(what: 'looking' | 'downloading', action: () => Promise<void>) {
    busy = what;
    said = undefined;
    error = undefined;
    try {
      await action();
    } catch (thrown) {
      error = words(thrown);
    }
    busy = undefined;
  }

  const look = () =>
    run('looking', async () => {
      if (!(await update.look())) said = 'You have the newest version.';
    });
  const install = () =>
    run('downloading', async () => {
      done = 0;
      await updateApi.install((bytes) => (done = bytes));
    });
</script>

<section aria-labelledby="updates">
  <h2 id="updates">Updates</h2>
  <p>New versions come from Hüter's page on GitHub. One is installed only if its signature is right.</p>
  <div><Button onclick={look} disabled={busy !== undefined}>Check for a new version</Button></div>
  <label>
    <input type="checkbox" bind:checked={() => update.automatic, (on) => (update.automatic = on)} />
    Also look when Hüter opens, at most once a day
  </label>
  {#if update.newer}
    <p>
      Version {update.newer.version} is ready, a download of {megabytes(update.newer.size)}. Hüter closes, Windows
      asks for permission, and Hüter opens again when it is done.
    </p>
    <div class="buttons">
      <Button onclick={install} disabled={busy !== undefined}>Download and install</Button>
      {#if busy === 'downloading'}<Button onclick={() => updateApi.stop()}>Stop</Button>{/if}
    </div>
    {#if busy === 'downloading'}
      <progress max={update.newer.size} value={done} aria-label="Download"></progress>
    {/if}
  {/if}
  <p role="status">{busy === 'looking' ? 'Looking…' : (said ?? '')}</p>
  {#if error}<p role="alert">{error}</p>{/if}
</section>

<style>
  section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--hu-space-3);
  }

  h2 {
    font: 700 1.125rem / 1.35 var(--hu-font-display);
  }

  p {
    color: var(--hu-text-2);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-3);
  }

  progress {
    width: 100%;
  }
</style>
