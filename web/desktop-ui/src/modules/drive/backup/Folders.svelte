<!-- The folders that are backed up. -->
<script lang="ts">
  import { Button, Icon } from '@huter/design-system';

  import Note from '../Note.svelte';
  import { problem } from '../api';
  import type { BackupApi } from './api';
  import { lastPart } from './words';

  interface Props {
    api: BackupApi;
    folders: string[];
    disabled: boolean;
  }

  let { api, folders = $bindable(), disabled }: Props = $props();

  let error = $state('');

  async function change(job: () => Promise<string[] | null>) {
    error = '';
    try {
      folders = (await job()) ?? folders;
    } catch (thrown) {
      error = problem(thrown).text;
    }
  }
</script>

{#if folders.length}
  <ul>
    {#each folders as folder (folder)}
      <li>
        <Icon name="folder" size={18} />
        <span class="about"><strong>{lastPart(folder)}</strong> <span>{folder}</span></span>
        <Button
          kind="quiet"
          {disabled}
          aria-label="Don't back up {lastPart(folder)}"
          onclick={() => change(() => api.removeFolder(folder))}>Don't back up</Button
        >
      </li>
    {/each}
  </ul>
{:else}
  <p>No folder is picked yet.</p>
{/if}
{#if error}<Note status="attention">{error}</Note>{/if}
<div><Button {disabled} onclick={() => change(() => api.addFolder())}>Add a folder</Button></div>

<style>
  p {
    color: var(--hu-text-2);
  }

  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-2) var(--hu-space-3);
    min-height: 48px;
    border-bottom: 1px solid var(--hu-border);
  }

  .about {
    display: flex;
    flex: 1 1 200px;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0 var(--hu-space-3);
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .about > span {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }
</style>
