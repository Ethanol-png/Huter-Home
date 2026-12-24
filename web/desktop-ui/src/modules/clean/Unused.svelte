<script lang="ts">
  import { Button } from '@huter/design-system';
  import { tick } from 'svelte';

  import { date, size } from '../../lib/pc/words';
  import { unused } from './unused-folders.svelte';

  const day = (seconds: number) => date(new Date(seconds * 1000).toISOString().slice(0, 10));

  let section = $state<HTMLElement>();
  /** This part ends the screen, so what follows the button would be below the window. */
  const bringUp = async () => {
    await tick();
    section?.scrollIntoView({ block: 'nearest' });
  };

  async function look() {
    const looked = unused.look();
    await bringUp();
    await looked;
    // It can take minutes. Whoever scrolled away in the meantime stays where they are.
    if (section && section.getBoundingClientRect().top < window.innerHeight) await bringUp();
  }
</script>

<section aria-labelledby="unused-heading" aria-busy={unused.looking} bind:this={section}>
  <h2 id="unused-heading">Unused program folders</h2>
  <p>
    Looks for folders with program files that no installed app, service, shortcut or scheduled task points at, and that
    haven't changed for six months. Folders that are mostly Microsoft's are left out. Hüter only lists them. It can't be
    sure nothing needs them, so it doesn't remove them.
  </p>
  <Button onclick={look}>{unused.looking ? 'Looking' : unused.found ? 'Look again' : 'Look'}</Button>
  {#if unused.looking}<p role="status">Looking through your program folders. This can take a few minutes.</p>{/if}
  {#if unused.error}<p role="alert">{unused.error}</p>{/if}

  {#if unused.found && !unused.looking}
    {#if unused.found.not_checked.length}
      <p>
        Hüter couldn't check {unused.found.not_checked.join(', ')}, so something there may use one of these.
      </p>
    {/if}
    {#if unused.found.folders.length}
      <ul aria-label="Folders that may be unused">
        {#each unused.found.folders as found (found.folder)}
          <li>
            <span class="folder">{found.folder}</span>
            <span class="facts">
              {size(found.bytes)}, {found.programs === 1 ? '1 program file' : `${found.programs} program files`}, last
              changed {day(found.newest)}
            </span>
          </li>
        {/each}
      </ul>
      <p>
        If you know one is from an app you removed, you can delete it in File Explorer. If you don't recognise it, leave
        it.
      </p>
    {:else}
      <p>No folder stood out.</p>
    {/if}
  {/if}
</section>

<style>
  section {
    margin-top: var(--hu-space-6);
  }

  h2 {
    margin-bottom: var(--hu-space-2);
    font-size: var(--hu-size-20);
  }

  p {
    max-width: 68ch;
    margin: 0 0 var(--hu-space-4);
    color: var(--hu-text-2);
  }

  ul {
    margin: var(--hu-space-4) 0;
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  li {
    padding: var(--hu-space-3) var(--hu-space-5);
  }

  li + li {
    border-top: 1px solid var(--hu-border);
  }

  .folder {
    display: block;
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  .facts {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }
</style>
