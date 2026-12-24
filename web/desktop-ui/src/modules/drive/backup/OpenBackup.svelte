<!-- An open backup: back up now, look into versions, restore. -->
<script lang="ts">
  import { Button, Pill } from '@huter/design-system';
  import { tick } from 'svelte';

  import type { Menus } from '../../../lib/encryption/menus';
  import { reveal } from '../../../lib/reveal';
  import Card from '../Card.svelte';
  import LookAfter from '../LookAfter.svelte';
  import Note from '../Note.svelte';
  import { size, type DriveApi } from '../api';
  import Folders from './Folders.svelte';
  import VersionFiles from './VersionFiles.svelte';
  import Working from './Working.svelte';
  import type { BackupApi, OpenBackup } from './api';
  import { backups } from './store.svelte';
  import { afterRun, files, when } from './words';

  interface Props {
    api: BackupApi;
    driveApi: DriveApi;
    menus: Menus;
    backup: OpenBackup;
    folders: string[];
    onlock: () => void;
    onnewcode: (code: string) => void;
  }

  let { api, driveApi, menus, backup, folders = $bindable(), onlock, onnewcode }: Props = $props();

  let looking = $state<number>();
  let removing = $state<number>();

  const busy = $derived(backups.doing !== undefined);
  const said = $derived(backups.said);
  const cipher = $derived(menus.ciphers.find((c) => c.id === backup.info.cipher)?.label);
  const type = $derived(menus.types.find((t) => t.id === backup.info.method)?.label);
  const lookingAt = $derived(backup.versions.find((v) => v.made === looking));
  /** What was started somewhere down the screen is reported there, where it can be seen. */
  const inFiles = $derived(typeof backups.at === 'object' && 'file' in backups.at && lookingAt !== undefined);
  const inCare = $derived(backups.at === 'care');
  const atVersion = $derived(typeof backups.at === 'object' && 'version' in backups.at ? backups.at : undefined);
  const versionHere = $derived(
    backup.versions.some((v) => v.made === atVersion?.version) ? atVersion?.version : undefined,
  );
  /** Where to say it if the version left the list. */
  const versionGone = $derived(
    atVersion && versionHere === undefined ? Math.min(atVersion.index, backup.versions.length) : -1,
  );
  const atTop = $derived(!inFiles && !inCare && !atVersion);

  let filesCard = $state<HTMLElement>();

  /** The files come below the list of versions, which may be long. */
  async function lookInside(made: number) {
    looking = made;
    await tick();
    filesCard?.scrollIntoView({ block: 'nearest' });
  }

  const run = () => backups.run(api, 'Backing up', async (report) => afterRun(await api.run(report)), true);

  const remove = (made: number) =>
    backups.run(
      api,
      'Removing the version',
      async () => {
        removing = undefined;
        await api.removeVersion(made);
        return { status: 'good', text: `The version from ${when(made)} is removed. The others are complete.` };
      },
      false,
      { version: made, index: backup.versions.findIndex((v) => v.made === made) },
    );

  async function changePassword(password: string) {
    await backups.run(
      api,
      'Changing the password',
      async () => {
        await api.changePassword(password);
        return { status: 'good', text: 'The new password works from now on.' };
      },
      false,
      'care',
    );
    return backups.said?.status === 'good';
  }

  const newCode = () =>
    backups.run(
      api,
      'Making a new recovery code',
      async () => {
        onnewcode(await api.newRecoveryCode());
        return undefined;
      },
      false,
      'care',
    );
</script>

{#snippet became()}
  {#if busy}
    <div {@attach reveal}><Working {api} /></div>
  {:else if said}
    <div {@attach reveal}>
      <Note status={said.status}>
        {said.text}
        {#each said.more ?? [] as line (line)}<br />{line}{/each}
      </Note>
    </div>
  {/if}
{/snippet}

{#snippet removed()}<li><div class="became">{@render became()}</div></li>{/snippet}

<Card title={backup.info.name}>
  {#snippet aside()}
    <Button icon="drive-locked" disabled={busy} onclick={onlock}>Lock the backup</Button>
  {/snippet}
  <p class="facts">
    <Pill kind="info">Open</Pill>
    {#if backup.read_only}<Pill>Read-only</Pill>{/if}
    <span>{type}, {cipher}. In {backup.folder}.</span>
  </p>
  {#if backup.repairs.length}
    <Note status="info">
      The backup wasn't locked before its drive was unplugged last time. What was damaged has been put right from its spare
      copy.
    </Note>
  {/if}
  {#if busy}
    {#if atTop}<Working {api} />{/if}
    <p class="hint">Leave the drive plugged in. You can use other parts of Hüter meanwhile.</p>
  {:else if !backup.read_only}
    <div><Button kind="primary" icon="backup" disabled={!folders.length} onclick={run}>Back up now</Button></div>
  {/if}
  {#if said && atTop}
    <Note status={said.status}>
      {said.text}
      {#each said.more ?? [] as line (line)}<br />{line}{/each}
    </Note>
  {/if}
</Card>

<Card title="Versions">
  {#if backup.versions.length || versionGone >= 0}
    <ul>
      {#each backup.versions as version, index (version.made)}
        {#if versionGone === index}{@render removed()}{/if}
        <li>
          <span class="about">
            <strong>{when(version.made)}</strong>
            <span>
              {files(version.files)}, {size(version.bytes)} · {size(version.new_bytes)} new · from {version.pc}
            </span>
          </span>
          {#if removing === version.made}
            <Button kind="danger" disabled={busy} onclick={() => remove(version.made)}>Remove for good</Button>
            <Button onclick={() => (removing = undefined)}>Keep it</Button>
          {:else}
            <Button
              disabled={busy}
              aria-label="Look inside and restore from {when(version.made)}"
              onclick={() => lookInside(version.made)}>Look inside and restore</Button
            >
            {#if !backup.read_only}
              <Button
                kind="quiet"
                disabled={busy}
                aria-label="Remove the version from {when(version.made)}"
                onclick={() => (removing = version.made)}>Remove</Button
              >
            {/if}
          {/if}
          {#if versionHere === version.made}<div class="became">{@render became()}</div>{/if}
        </li>
      {/each}
      {#if versionGone === backup.versions.length}{@render removed()}{/if}
    </ul>
  {/if}
  {#if backup.versions.length}
    <p class="hint">Each version is complete. A file that hasn't changed is stored once and shared by all of them.</p>
  {:else}
    <p>There is no version yet. The first backup copies everything, so it takes the longest.</p>
  {/if}
</Card>

{#if lookingAt}
  <div bind:this={filesCard}>
    <VersionFiles {api} version={lookingAt} onclose={() => (looking = undefined)} />
  </div>
{/if}

<Card title="Folders to back up">
  <Folders {api} bind:folders disabled={busy} />
</Card>

<LookAfter
  api={driveApi}
  title="Look after this backup"
  info={backup.info}
  readOnly={backup.read_only}
  {busy}
  onpassword={changePassword}
  onnewcode={newCode}
>
  {#snippet outcome()}{#if inCare}{@render became()}{/if}{/snippet}
  Unplug the drive when you aren't backing up. Ransomware on this PC can't reach a drive that isn't there. A new recovery
  code replaces the old one.
</LookAfter>

<style>
  .facts {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-3);
  }

  p {
    color: var(--hu-text-2);
    overflow-wrap: anywhere;
  }

  .hint {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }

  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-2) var(--hu-space-4);
    padding: var(--hu-space-3) 0;
    border-bottom: 1px solid var(--hu-border);
  }

  .became {
    flex-basis: 100%;
  }

  .about {
    display: grid;
    flex: 1 1 240px;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .about > span {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }
</style>
