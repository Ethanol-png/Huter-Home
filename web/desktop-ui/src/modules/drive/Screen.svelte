<script lang="ts">
  import { onMount } from 'svelte';
  import { Button, Icon, Pill } from '@huter/design-system';

  import { loadMenus, type Menus } from '../../lib/encryption/menus';
  import Browser from './Browser.svelte';
  import Card from './Card.svelte';
  import CreateDrive from './CreateDrive.svelte';
  import Note from './Note.svelte';
  import RecoveryCard from './RecoveryCard.svelte';
  import UnlockDrive from './UnlockDrive.svelte';
  import { driveApi, problem, size, type DriveApi, type OpenDrive, type PluggedIn } from './api';
  import type { CardWords } from './card';
  import module from './module';
  import { folderPlace, stickPlace, type Place } from './place';

  type Step =
    | { at: 'pick' }
    | { at: 'create' | 'unlock'; place: Place }
    | { at: 'card'; card: CardWords }
    | { at: 'open' };

  let api = $state.raw<DriveApi>();
  let menus = $state.raw<Menus>();
  let sticks = $state.raw<PluggedIn[]>();
  let drive = $state.raw<OpenDrive>();
  let step = $state.raw<Step>({ at: 'pick' });
  let error = $state('');
  let lockedItself = $state(false);

  const later = module.features.filter((f) => !f.ready);

  async function look() {
    if (!api) return;
    try {
      sticks = await api.list();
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

  function go(place: Place) {
    error = '';
    lockedItself = false;
    step = { at: place.vault ? 'unlock' : 'create', place };
  }

  async function pickFolder() {
    error = '';
    try {
      const picked = await api?.pickFolder();
      if (picked) go(folderPlace(picked));
    } catch (thrown) {
      error = problem(thrown).text;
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
      place={step.place}
      oncancel={back}
      onmade={(made) => {
        drive = made.drive;
        step = {
          at: 'card',
          card: {
            drive: made.drive.info.name,
            recoveryCode: made.recovery_code,
            setupKey: made.setup_key,
            made: made.drive.info.created,
          },
        };
      }}
    />
  {:else if step.at === 'unlock' && step.place.vault}
    <UnlockDrive
      {api}
      {menus}
      folder={step.place.path}
      info={step.place.vault}
      oncancel={back}
      onopen={(opened) => {
        drive = opened;
        step = { at: 'open' };
      }}
    />
  {:else if step.at === 'card'}
    <RecoveryCard {api} card={step.card} ondone={() => (step = { at: 'open' })} />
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
          card: { drive: drive.info.name, recoveryCode, setupKey: null, made: Math.floor(Date.now() / 1000) },
        };
      }}
    />
  {:else}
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
            </li>
          {/each}
        </ul>
      {:else}
        <p>No USB drive is plugged in. Plug one in and it shows up here.</p>
      {/if}
      <p>
        Making an encrypted drive adds one folder to the stick. It never erases or formats anything, and it's the same on
        Windows and Linux.
      </p>
      <div><Button onclick={pickFolder}>Use a folder on this PC instead</Button></div>
    </Card>
    <Card title="Coming later">
      <ul class="later">
        {#each later as feature (feature.label)}<li>{feature.label} <Pill>Soon</Pill></li>{/each}
      </ul>
    </Card>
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
