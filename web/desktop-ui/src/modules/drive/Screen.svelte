<script lang="ts">
  import { onMount } from 'svelte';
  import { Button, Icon, Pill } from '@huter/design-system';

  import { loadMenus, type Menus } from '../../lib/encryption/menus';
  import { reveal } from '../../lib/reveal';
  import Backups from './backup/Backups.svelte';
  import Browser from './Browser.svelte';
  import Card from './Card.svelte';
  import CreateDrive from './CreateDrive.svelte';
  import FolderLock from './folder/FolderLock.svelte';
  import Note from './Note.svelte';
  import RecoveryCard from './RecoveryCard.svelte';
  import UnlockDrive from './UnlockDrive.svelte';
  import {
    driveApi,
    named,
    problem,
    size,
    thisSystem,
    type DriveApi,
    type OpenDrive,
    type PluggedIn,
    type TravelApp,
  } from './api';
  import type { CardWords } from './card';
  import module from './module';
  import { folderPlace, stickPlace, type Place } from './place';
  import Shredder from './shred/Shredder.svelte';

  type Step =
    | { at: 'pick' }
    | { at: 'create' | 'unlock'; place: Place }
    | { at: 'card'; card: CardWords; folder: string }
    | { at: 'open' };

  let api = $state.raw<DriveApi>();
  let menus = $state.raw<Menus>();
  let sticks = $state.raw<PluggedIn[]>();
  let drive = $state.raw<OpenDrive>();
  let step = $state.raw<Step>({ at: 'pick' });
  let error = $state('');
  /** What went wrong with a button in the list of sticks: the stick's path, or the folder button. */
  let failed = $state.raw<{ at: string; text: string }>();
  let lockedItself = $state(false);
  /** Whether a backup is open or being set up, which takes the whole screen. */
  let inBackup = $state(false);
  /** Whether a folder is being locked, which takes the whole screen. */
  let inFolder = $state(false);
  /** The travelling app on each stick. Read once per stick: it takes a moment. */
  let travelApps = $state<Record<string, TravelApp | null>>({});

  const later = module.features.filter((f) => !f.ready);

  async function look() {
    if (!api) return;
    try {
      const now = await api.list();
      const known = travelApps;
      travelApps = Object.fromEntries(now.flatMap(({ path }) => (path in known ? [[path, known[path] ?? null]] : [])));
      sticks = now;
      for (const { path, vault } of now) {
        if (vault && !(path in travelApps)) travelApps[path] = await api.travelApp(path).catch(() => null);
      }
    } catch (thrown) {
      error = problem(thrown).text;
    }
  }

  onMount(() => {
    let stop: (() => void) | undefined;
    let gone = false;
    void (async () => {
      try {
        const [ready, words] = await Promise.all([driveApi(), loadMenus()]);
        if (gone) return;
        api = ready;
        menus = words;
        stop = ready.onLocked(() => {
          drive = undefined;
          step = { at: 'pick' };
          lockedItself = true;
          void look();
        });
        drive = (await ready.current()) ?? undefined;
        if (drive) step = { at: 'open' };
        await look();
      } catch (thrown) {
        error = problem(thrown).text;
      }
    })();
    // Notices a stick that was plugged in while this list is showing.
    const timer = setInterval(() => {
      if (step.at === 'pick' && !document.hidden) void look();
    }, 4000);
    return () => {
      gone = true;
      clearInterval(timer);
      stop?.();
    };
  });

  async function putTravelApp(path: string) {
    failed = undefined;
    try {
      await api?.putTravelApp(path);
      travelApps[path] = 'same';
    } catch (thrown) {
      failed = { at: path, text: problem(thrown).text };
    }
  }

  /** Goes onto every new stick, so that the drive opens on other PCs. */
  async function addTravelApp(path: string) {
    try {
      // Nothing to add if this Hüter was built without the app.
      if (!api || (await api.travelApp(path)) === null) return;
      await api.putTravelApp(path);
      travelApps[path] = 'same';
    } catch (thrown) {
      error = `The drive is made, but the app that opens it on other PCs couldn't be put on the stick. ${problem(thrown).text}`;
    }
  }

  function go(place: Place) {
    error = '';
    failed = undefined;
    lockedItself = false;
    step = { at: place.vault ? 'unlock' : 'create', place };
  }

  async function pickFolder() {
    failed = undefined;
    try {
      const picked = await api?.pickFolder();
      if (picked) go(folderPlace(picked));
    } catch (thrown) {
      failed = { at: 'folder', text: problem(thrown).text };
    }
  }

  async function lock() {
    await api?.lock();
    drive = undefined;
    back();
  }

  function back() {
    step = { at: 'pick' };
    void look();
  }
</script>

<div class="page">
  {#if error}<Note status="attention">{error}</Note>{/if}
  {#if !api || !menus}
    {#if !error}<p role="status">Looking for USB drives…</p>{/if}
  {:else if step.at === 'create'}
    <CreateDrive
      {api}
      {menus}
      kind="drive"
      path={step.place.path}
      suggestion={step.place.name}
      largestFile={step.place.largestFile}
      stick={step.place.stick}
      oncancel={back}
      onmake={async (settings) => {
        if (!api || step.at !== 'create') return;
        const { stick, path } = step.place;
        const made = await api.create(settings);
        drive = made.drive;
        if (stick) await addTravelApp(path);
        step = {
          at: 'card',
          card: {
            kind: 'drive',
            name: made.drive.info.name,
            recoveryCode: made.recovery_code,
            setupKey: made.setup_key,
            made: made.drive.info.created,
          },
          folder: settings.folder,
        };
      }}
    />
  {:else if step.at === 'unlock' && step.place.vault}
    <UnlockDrive
      {api}
      {menus}
      folder={step.place.path}
      info={step.place.vault}
      kind="drive"
      oncancel={back}
      onunlock={async (unlock) => {
        drive = await api?.unlock(unlock);
        step = { at: 'open' };
      }}
    />
  {:else if step.at === 'card'}
    <RecoveryCard {api} card={step.card} folder={step.folder} ondone={() => (step = { at: 'open' })} />
  {:else if step.at === 'open' && drive}
    <Browser
      {api}
      {menus}
      bind:drive
      onlock={lock}
      onnewcode={(recoveryCode) => {
        if (!drive) return;
        step = {
          at: 'card',
          card: { kind: 'drive', name: drive.info.name, recoveryCode, setupKey: null, made: Math.floor(Date.now() / 1000) },
          folder: drive.folder,
        };
      }}
    />
  {:else}
    {#if !inBackup && !inFolder}
      {#if lockedItself}<Note status="info">The drive locked itself. Its keys are wiped from memory.</Note>{/if}
      <Card title="USB drives">
        {#snippet aside()}<Button kind="quiet" icon="updates" onclick={look}>Look again</Button>{/snippet}
        {#if sticks?.length}
          <ul class="sticks">
            {#each sticks as stick (stick.path)}
              <li>
                <span class="icon"><Icon name={stick.vault ? 'drive-locked' : 'drive'} size={28} /></span>
                <span class="about">
                  <strong>{stick.vault?.name ?? (stick.label || 'USB drive')}</strong>
                  <span>
                    {stick.path} · {size(stick.free)} free of {size(stick.total)}
                  </span>
                </span>
                {#if stick.vault}
                  <Pill kind="info">Encrypted drive</Pill>
                  <Button kind="primary" onclick={() => go(stickPlace(stick))} aria-label="Open {stick.vault.name}">Open</Button>
                {:else if stick.read_only}
                  <Pill>Read-only</Pill>
                {:else}
                  <Button
                    kind="primary"
                    onclick={() => go(stickPlace(stick))}
                    aria-label="Add an encrypted drive to {stick.label || stick.path}">Add an encrypted drive</Button
                  >
                {/if}
                {#if stick.vault && travelApps[stick.path] === 'different'}
                  <div class="wide">
                    <Note status="attention">
                      The "Open Huter Drive" app on this stick isn't the one this Hüter would put there. It may be from another
                      version, or somebody may have swapped it. Don't type your password into it.
                    </Note>
                    <Button disabled={stick.read_only} onclick={() => putTravelApp(stick.path)}>Replace it</Button>
                  </div>
                {:else if stick.vault && travelApps[stick.path] === 'none' && !stick.read_only}
                  <div class="wide">
                    <span class="hint">Only PCs with Hüter can open this drive.</span>
                    <Button kind="quiet" onclick={() => putTravelApp(stick.path)}>
                      Add the small app that opens it on PCs without Hüter
                    </Button>
                  </div>
                {:else if stick.vault && travelApps[stick.path] === 'same'}
                  <span class="wide hint">
                    Opens on PCs without Hüter, with the "Open Huter Drive" app on the stick, if they run {thisSystem()}. On
                    your own PC, open it here.
                  </span>
                {/if}
                {#if failed?.at === stick.path}
                  <div class="wide" {@attach reveal}><Note status="attention">{failed.text}</Note></div>
                {/if}
                {#if stick.vault && stick.loose.length}
                  <div class="wide">
                    <Note status="attention">
                      Not everything on this stick is encrypted: {named(stick.loose)}. Open the drive to move it in.
                    </Note>
                  </div>
                {/if}
              </li>
            {/each}
          </ul>
        {:else}
          <p>No USB drive is plugged in. Plug one in and it shows up here.</p>
        {/if}
        <p>
          Making an encrypted drive adds a folder to the stick, and a small app that opens it. It never erases or formats
          anything.
        </p>
        {#if failed?.at === 'folder'}<div {@attach reveal}><Note status="attention">{failed.text}</Note></div>{/if}
        <div><Button onclick={pickFolder}>Use a folder on this PC instead</Button></div>
      </Card>
    {/if}
    {#if !inBackup}<FolderLock driveApi={api} {menus} bind:active={inFolder} />{/if}
    {#if !inFolder}<Backups driveApi={api} {menus} bind:active={inBackup} />{/if}
    {#if !inBackup && !inFolder}
      <Shredder />
      <Card title="Coming later">
        <ul class="later">
          {#each later as feature (feature.label)}<li>{feature.label} <Pill>Soon</Pill></li>{/each}
        </ul>
      </Card>
    {/if}
  {/if}
</div>

<style>
  .page {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--hu-space-4);
    max-width: 980px;
  }

  p {
    color: var(--hu-text-2);
  }

  .sticks {
    display: grid;
    gap: var(--hu-space-3);
  }

  .sticks li {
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

  .wide {
    display: grid;
    flex-basis: 100%;
    gap: var(--hu-space-3);
    justify-items: start;
  }

  .hint {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }

  .later {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-3) var(--hu-space-5);
  }

  .later li {
    display: flex;
    align-items: center;
    gap: var(--hu-space-2);
  }
</style>
