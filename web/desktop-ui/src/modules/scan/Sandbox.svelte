<script lang="ts">
  import { Button } from '@huter/design-system';
  import { onMount } from 'svelte';

  import type { Problem } from '../../lib/bindings/Problem';
  import { reveal } from '../../lib/reveal';
  import { sandbox } from '../../lib/sandbox/api';
  import FileName from '../clean/FileName.svelte';

  /** `null` until Windows has said, and if it couldn't. */
  let installed = $state<boolean | null>(null);
  let picked = $state<string | null>(null);
  let problem = $state<string | null>(null);
  let opened = $state(false);
  let busy = $state(false);

  const words = (reason: unknown) => (reason as Problem).text ?? String(reason);

  onMount(async () => {
    try {
      const state = await (await sandbox()).state();
      installed = state.installed;
      picked ??= state.picked;
    } catch {
      // A click says why.
    }
  });

  async function act(what: () => Promise<void>) {
    busy = true;
    problem = null;
    opened = false;
    try {
      await what();
    } catch (reason) {
      problem = words(reason);
    } finally {
      busy = false;
    }
  }

  const pick = () =>
    act(async () => {
      picked = (await (await sandbox()).pick()) ?? picked;
    });

  const open = () =>
    act(async () => {
      await (await sandbox()).open();
      opened = true;
    });
</script>

<section aria-labelledby="sandbox-title">
  <h2 id="sandbox-title">Open a file in Windows Sandbox</h2>
  <p>
    Not sure about a file? Windows Sandbox is a second, throwaway Windows. Hüter puts a copy of the file in it, with no
    network. That keeps it apart from your files; it doesn't show that the file is safe. Close the sandbox and what
    happened inside is gone.
  </p>
  {#if installed === false}
    <p>
      Windows Sandbox isn't on this PC. Your edition of Windows may not have it (Home doesn't), or it is an optional
      feature that is switched off. On Pro, Enterprise or Education you can switch it on yourself: search for “Turn
      Windows features on or off”, tick Windows Sandbox and restart. Hüter doesn't change that.
    </p>
  {/if}
  {#if picked}<div class="file"><FileName path={picked} /></div>{/if}
  <div class="actions">
    <Button kind="quiet" onclick={pick} disabled={busy}>{picked ? 'Pick another file' : 'Pick a file'}</Button>
    {#if picked}<Button onclick={open} disabled={busy}>Open in Windows Sandbox</Button>{/if}
  </div>
  {#if problem}<p role="alert" {@attach reveal}>{problem}</p>{/if}
  <p role="status" class={{ empty: !opened }}>
    {#if opened}
      <span {@attach reveal}>
        Hüter asked Windows to open the sandbox, which can take a minute. In it, open the folder from-your-pc on the
        desktop and then the file. Only one sandbox can be open at a time.
      </span>
    {/if}
  </p>
</section>

<style>
  section {
    margin-top: var(--hu-space-5);
    padding: var(--hu-space-5);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  h2 {
    margin-bottom: var(--hu-space-2);
    font: 700 1.125rem / 1.35 var(--hu-font-display);
  }

  p {
    max-width: 68ch;
    margin-bottom: var(--hu-space-3);
    color: var(--hu-text-2);
  }

  .empty {
    display: none;
  }

  .file {
    min-width: 0;
    margin-bottom: var(--hu-space-3);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-3);
    margin-bottom: var(--hu-space-3);
  }
</style>
