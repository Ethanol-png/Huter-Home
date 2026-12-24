<!-- The backup part of the drive screen, from picking a place to restoring. -->
<script lang="ts">
  import { Button, Icon, Pill } from '@huter/design-system';
  import { onMount } from 'svelte';

  import type { Menus } from '../../../lib/encryption/menus';
  import { reveal } from '../../../lib/reveal';
  import Card from '../Card.svelte';
  import CreateDrive from '../CreateDrive.svelte';
  import Note from '../Note.svelte';
  import RecoveryCard from '../RecoveryCard.svelte';
  import UnlockDrive from '../UnlockDrive.svelte';
  import { problem, size, type DriveApi, type DriveInfo } from '../api';
  import type { CardWords } from '../card';
  import OpenBackup from './OpenBackup.svelte';
  import { backupApi, type BackupApi, type BackupOverview, type BackupPlace } from './api';
  import { backups } from './store.svelte';
  import { files, when } from './words';

  interface Props {
    driveApi: DriveApi;
    menus: Menus;
    /** Whether this takes the whole screen. */
    active: boolean;
  }

  let { driveApi, menus, active = $bindable() }: Props = $props();

  type Step =
    | { at: 'pick' }
    | { at: 'create'; place: BackupPlace }
    | { at: 'unlock'; folder: string; info: DriveInfo }
    | { at: 'card'; card: CardWords; folder: string };

  let api = $state.raw<BackupApi>();
  let overview = $state<BackupOverview>();
  let step = $state.raw<Step>({ at: 'pick' });
  let error = $state('');
  /** What went wrong with the button under the list of places. */
  let pickError = $state('');
  let lockedItself = $state(false);

  $effect(() => {
    active = step.at !== 'pick' || backups.open !== undefined;
  });

  async function look() {
    try {
      overview = await api?.overview();
    } catch (thrown) {
      error = problem(thrown).text;
    }
  }

  onMount(() => {
    let stop: (() => void) | undefined;
    let gone = false;
    void (async () => {
      const ready = await backupApi();
      if (gone) return;
      api = ready;
      stop = ready.onLocked(() => {
        backups.open = undefined;
        lockedItself = true;
        void look();
      });
      try {
        // While something is running, the store knows more than the app says.
        if (!backups.doing) backups.open = (await ready.current()) ?? undefined;
      } catch (thrown) {
        error = problem(thrown).text;
      }
      await look();
    })();
    const timer = setInterval(() => {
      if (!active && !document.hidden) void look();
    }, 4000);
    return () => {
      gone = true;
      clearInterval(timer);
      stop?.();
    };
  });

  function go(place: BackupPlace) {
    error = '';
    pickError = '';
    lockedItself = false;
    step = place.backup ? { at: 'unlock', folder: place.folder, info: place.backup } : { at: 'create', place };
  }

  async function pickPlace() {
    pickError = '';
    try {
      const picked = await api?.pickPlace();
      if (picked) go(picked);
    } catch (thrown) {
      pickError = problem(thrown).text;
    }
  }

  function back() {
    step = { at: 'pick' };
    void look();
  }

  async function lock() {
    try {
      await api?.lock();
      backups.open = undefined;
      backups.said = undefined;
      back();
    } catch (thrown) {
      error = problem(thrown).text;
    }
  }

  const now = () => Math.floor(Date.now() / 1000);
</script>

{#if error}<Note status="attention">{error}</Note>{/if}
{#if !api || !overview}
  {#if !error}<p role="status">Looking for backups…</p>{/if}
{:else if step.at === 'create'}
  <CreateDrive
    api={driveApi}
    {menus}
    kind="backup"
    path={step.place.path}
    suggestion="My backup"
    oncancel={back}
    onmake={async (settings) => {
      if (!api) return;
      const made = await api.create(settings);
      backups.said = undefined;
      backups.open = made.backup;
      const { name, created } = made.backup.info;
      step = {
        at: 'card',
        card: { kind: 'backup', name, recoveryCode: made.recovery_code, setupKey: made.setup_key, made: created },
        folder: settings.folder,
      };
    }}
  />
{:else if step.at === 'unlock'}
  <UnlockDrive
    api={driveApi}
    {menus}
    kind="backup"
    folder={step.folder}
    info={step.info}
    oncancel={back}
    onunlock={async (unlock) => {
      const opened = await api?.unlock(unlock);
      backups.said = undefined;
      backups.open = opened;
      step = { at: 'pick' };
    }}
  />
{:else if step.at === 'card'}
  <RecoveryCard api={driveApi} card={step.card} folder={step.folder} ondone={back} />
{:else if backups.open}
  <OpenBackup
    {api}
    {driveApi}
    {menus}
    backup={backups.open}
    bind:folders={overview.folders}
    onlock={lock}
    onnewcode={(recoveryCode) => {
      const name = backups.open?.info.name ?? '';
      const folder = backups.open?.folder ?? '';
      step = { at: 'card', card: { kind: 'backup', name, recoveryCode, setupKey: null, made: now() }, folder };
    }}
  />
{:else}
  {#if lockedItself}<Note status="info">The backup locked itself. Its keys are wiped from memory.</Note>{/if}
  <Card title="Backups">
    <p>
      {#if overview.last}
        Last backup: {when(overview.last.made)}, {files(overview.last.files)}, in "{overview.last.name}".
      {:else}
        Hüter hasn't backed up this PC yet.
      {/if}
      Backups are encrypted like a drive, keep earlier versions of your files, and only store what's new.
    </p>
    {#if overview.places.length}
      <ul>
        {#each overview.places as place (place.folder)}
          <li>
            <span class="icon"><Icon name="backup" size={28} /></span>
            <span class="about">
              <strong>{place.backup?.name ?? (place.stick?.label || 'USB drive')}</strong>
              <span>
                {place.stick ? `${place.path} · ${size(place.stick.free)} free of ${size(place.stick.total)}` : place.path}
              </span>
            </span>
            {#if place.backup}
              <Pill kind="info">Encrypted backup</Pill>
              <Button kind="primary" onclick={() => go(place)} aria-label="Open the backup {place.backup.name}">Open</Button>
            {:else if place.stick?.read_only}
              <Pill>Read-only</Pill>
            {:else}
              <Button onclick={() => go(place)} aria-label="Set up a backup on {place.stick?.label || place.path}">
                Set up a backup
              </Button>
            {/if}
          </li>
        {/each}
      </ul>
    {:else}
      <p>Plug in a USB drive, or pick an external hard drive or another folder.</p>
    {/if}
    {#if pickError}<div {@attach reveal}><Note status="attention">{pickError}</Note></div>{/if}
    <div><Button onclick={pickPlace}>Use another drive or folder</Button></div>
  </Card>
{/if}

<style>
  p {
    color: var(--hu-text-2);
    overflow-wrap: anywhere;
  }

  ul {
    display: grid;
    gap: var(--hu-space-3);
  }

  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-3) var(--hu-space-4);
    padding: var(--hu-space-4);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-control);
    background: var(--hu-panel);
  }

  .icon {
    display: inline-grid;
    color: var(--hu-accent-text);
  }

  .about {
    display: grid;
    flex: 1 1 200px;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .about > span {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }
</style>
