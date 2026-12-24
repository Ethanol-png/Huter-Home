<script lang="ts">
  import { Button } from '@huter/design-system';
  import { onMount } from 'svelte';

  import type { Extension } from '../../lib/bindings/extensions/Extension';
  import type { Installed } from '../../lib/bindings/extensions/Installed';
  import { pc } from '../../lib/pc/api';

  let installed = $state.raw<Installed | null>(null);
  let error = $state<string | null>(null);
  let busy = $state(false);

  async function load() {
    busy = true;
    error = null;
    try {
      installed = await (await pc()).browserExtensions();
    } catch (reason) {
      error = String(reason);
    } finally {
      busy = false;
    }
  }

  const running = ({ on }: Extension) => (on === null ? "Couldn't tell if it is on" : on ? 'On' : 'Off');

  onMount(load);
</script>

<section aria-labelledby="extensions-title" aria-busy={busy}>
  <h2 id="extensions-title">Browser extensions</h2>
  <p class="note">
    What is installed in Chrome, Edge, Brave and Firefox. Hüter doesn't judge them and changes nothing. Remove one you don't
    know in the browser's own list of extensions. Extensions loaded from a folder on this PC, as developers do, aren't listed
    for Chrome, Edge and Brave.
  </p>
  {#if error}<p role="alert">{error}</p>{/if}
  {#if installed}
    {#if installed.unread.length > 0}
      <ul aria-label="Couldn't be read">
        {#each installed.unread as { browser, profile } (`${browser}/${profile}`)}
          <li>{browser}{profile === null ? '' : `, ${profile}`}: couldn't be read, so its extensions may be missing here.</li>
        {/each}
      </ul>
    {/if}
    {#if installed.extensions.length > 0}
      <ul class="list" aria-label="Installed extensions">
        {#each installed.extensions as extension (`${extension.browser}/${extension.profile}/${extension.id}`)}
          <li>
            <strong><bdi>{extension.name ?? `Name couldn't be read (${extension.id})`}</bdi></strong>
            <span class="note">{extension.browser}, <bdi>{extension.profile}</bdi>. {running(extension)}.</span>
            {#if extension.every_site}
              <span class="reach">Can read and change every website</span>
            {:else if extension.every_site === null}
              <span class="note">Couldn't tell which websites it can reach.</span>
            {/if}
          </li>
        {/each}
      </ul>
    {:else if installed.unread.length === 0}
      <p>
        {installed.profiles === 0
          ? 'No profile of Chrome, Edge, Brave or Firefox was found.'
          : 'No extensions were found.'}
      </p>
    {/if}
  {/if}
  <Button onclick={load} disabled={busy}>{busy ? 'Looking' : 'Look again'}</Button>
</section>

<style>
  section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    justify-items: start;
    gap: var(--hu-space-3);
    padding: var(--hu-space-5);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  h2 {
    font: 700 1.125rem / 1.35 var(--hu-font-display);
  }

  .note {
    max-width: 68ch;
    color: var(--hu-text-2);
    font-size: var(--hu-size-14);
  }

  ul {
    display: grid;
    gap: var(--hu-space-2);
    justify-self: stretch;
    overflow-wrap: anywhere;
  }

  .reach {
    font: 700 var(--hu-size-14) / 1.35 var(--hu-font-display);
  }

  .list li {
    display: grid;
    gap: 4px;
    padding: var(--hu-space-3) 0;
    border-top: 1px solid var(--hu-border);
    overflow-wrap: anywhere;
  }
</style>
