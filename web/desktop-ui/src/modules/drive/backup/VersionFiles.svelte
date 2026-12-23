<!-- The files in one version, to restore all or some of them. -->
<script lang="ts">
  import { Button, Icon } from '@huter/design-system';

  import { reveal } from '../../../lib/reveal';
  import Card from '../Card.svelte';
  import Crumbs from '../Crumbs.svelte';
  import Note from '../Note.svelte';
  import { problem, size } from '../api';
  import Working from './Working.svelte';
  import type { BackupApi, FileRow, Version } from './api';
  import { backups } from './store.svelte';
  import { afterCheck, afterRestore, files, when } from './words';

  interface Props {
    api: BackupApi;
    version: Version;
    onclose: () => void;
  }

  let { api, version, onclose }: Props = $props();

  let folder = $state('');
  let rows = $state.raw<FileRow[]>();
  let error = $state('');
  /** The folder that couldn't be opened. */
  let unopened = $state('');
  const busy = $derived(backups.doing !== undefined);
  /** Under which row to say what happened; under the buttons if its row isn't showing. */
  const here = $derived.by(() => {
    const at = backups.at;
    if (typeof at !== 'object' || !('file' in at)) return undefined;
    return rows?.some((row) => row.path === at.file) ? at.file : '';
  });
  const errorHere = $derived(error && rows?.some((row) => row.path === unopened) ? unopened : undefined);

  async function go(to: string) {
    error = '';
    try {
      rows = await api.files(version.made, to || null);
      folder = to;
    } catch (thrown) {
      unopened = to;
      error = problem(thrown).text;
    }
  }

  $effect(() => {
    // Also when another version is picked.
    void version.made;
    void go('');
  });

  const restore = (path: string | null) =>
    backups.run(
      api,
      'Restoring',
      async (report) => {
        const done = await api.restore(version.made, path, report);
        return done ? afterRestore(done) : undefined;
      },
      true,
      { file: path ?? '' },
    );

  const check = () =>
    backups.run(api, 'Reading every file', async (report) => afterCheck(await api.check(version.made, report)), true, {
      file: '',
    });
</script>

{#snippet outcome()}
  {#if busy}
    <div {@attach reveal}><Working {api} /></div>
  {:else if backups.said}
    <div {@attach reveal}>
      <Note status={backups.said.status}>
        {backups.said.text}
        {#each backups.said.more ?? [] as line (line)}<br />{line}{/each}
      </Note>
    </div>
  {/if}
{/snippet}

<Card title="Files from {when(version.made)}">
  {#snippet aside()}<Button kind="quiet" onclick={onclose}>Close</Button>{/snippet}
  <p>Restored files go into a new folder in a place you pick. Nothing you have now is replaced.</p>
  <div class="buttons">
    <Button kind="primary" disabled={busy} onclick={() => restore(null)}>Restore everything</Button>
    <Button disabled={busy} onclick={check}>Check this version</Button>
  </div>
  {#if here === ''}{@render outcome()}{/if}
  {#if error && errorHere === undefined}<Note status="attention">{error}</Note>{/if}
  <Crumbs {folder} top="All folders" onpick={go} />
  {#if rows}
    <ul>
      {#each rows as row (row.path)}
        <li>
          <span class="name">
            <Icon name={row.folder ? 'folder' : 'file'} size={18} />
            {#if row.folder}
              <button type="button" onclick={() => go(row.path)}>{row.name}</button>
            {:else}
              <span>{row.name}</span>
            {/if}
          </span>
          <span class="size">{row.folder ? `${files(row.files)}, ` : ''}{size(row.size)}</span>
          <Button kind="quiet" disabled={busy} aria-label="Restore {row.name}" onclick={() => restore(row.path)}>Restore</Button>
          {#if here === row.path}<div class="outcome">{@render outcome()}</div>{/if}
          {#if errorHere === row.path}
            <div class="outcome" {@attach reveal}><Note status="attention">{error}</Note></div>
          {/if}
        </li>
      {:else}
        <li class="size">This folder was empty.</li>
      {/each}
    </ul>
  {:else if !error}
    <p role="status">Reading the list of files…</p>
  {/if}
</Card>

<style>
  p {
    color: var(--hu-text-2);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-3);
  }

  ul {
    border-top: 1px solid var(--hu-border);
  }

  li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    align-items: center;
    gap: var(--hu-space-2) var(--hu-space-4);
    min-height: 52px;
    border-bottom: 1px solid var(--hu-border);
  }

  .outcome {
    grid-column: 1 / -1;
    justify-self: stretch;
    padding-bottom: var(--hu-space-3);
  }

  .name {
    display: flex;
    align-items: center;
    gap: var(--hu-space-3);
    overflow-wrap: anywhere;
  }

  .name button {
    min-height: 24px;
    padding: 0;
    border: 0;
    background: none;
    font-weight: 600;
    text-align: left;
    cursor: pointer;
  }

  .name button:hover {
    text-decoration: underline;
  }

  .size {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }

  @media (max-width: 760px) {
    li {
      grid-template-columns: minmax(0, 1fr);
      justify-items: start;
      padding: var(--hu-space-3) 0;
    }
  }
</style>
