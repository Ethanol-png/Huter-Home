<script lang="ts">
  import { onDestroy } from 'svelte';
  import { Button } from '@huter/design-system';

  import type { Menus } from '../../../lib/encryption/menus';
  import { reveal } from '../../../lib/reveal';
  import Card from '../Card.svelte';
  import CreateDrive from '../CreateDrive.svelte';
  import Note from '../Note.svelte';
  import RecoveryCard from '../RecoveryCard.svelte';
  import { problem, size, type DriveApi } from '../api';
  import type { CardWords } from '../card';
  import { folderApi, type Chosen, type FolderApi, type Locked } from './api';

  interface Props {
    driveApi: DriveApi;
    menus: Menus;
    /** True while a folder is being set up, which takes the whole screen. */
    active: boolean;
  }

  let { driveApi, menus, active = $bindable() }: Props = $props();

  type Step =
    | { at: 'start' }
    | { at: 'form'; chosen: Chosen }
    | { at: 'card'; chosen: Chosen; card: CardWords }
    | { at: 'lock'; chosen: Chosen }
    | { at: 'done'; chosen: Chosen; locked: Locked };

  let api: FolderApi | undefined;
  let step = $state.raw<Step>({ at: 'start' });
  let refused = $state.raw<Chosen>();
  let error = $state('');
  let busy = $state(false);
  let done = $state(0);

  async function folders(): Promise<FolderApi> {
    return (api ??= await folderApi());
  }

  onDestroy(() => void api?.done());

  async function pick() {
    error = '';
    refused = undefined;
    try {
      const chosen = await (await folders()).pick();
      if (!chosen) return;
      if (chosen.reasons.length) refused = chosen;
      else {
        step = { at: 'form', chosen };
        active = true;
      }
    } catch (thrown) {
      error = problem(thrown).text;
    }
  }

  function leave() {
    void api?.done();
    step = { at: 'start' };
    active = false;
    error = '';
  }

  async function lockNow(chosen: Chosen) {
    busy = true;
    error = '';
    done = 0;
    try {
      const locked = await (await folders()).run((bytes) => (done = bytes));
      step = { at: 'done', chosen, locked };
    } catch (thrown) {
      error = problem(thrown).text;
    }
    busy = false;
  }
</script>

{#if step.at === 'form'}
  {const chosen = $derived(step.chosen)}
  <CreateDrive
    api={driveApi}
    {menus}
    kind="folder"
    path={chosen.store}
    suggestion={chosen.name.slice(0, 60)}
    holds={chosen}
    oncancel={leave}
    onmake={async (settings) => {
      const card = await (await folders()).create(settings);
      step = {
        at: 'card',
        chosen,
        card: {
          kind: 'folder',
          name: card.name,
          recoveryCode: card.recovery_code,
          setupKey: card.setup_key,
          made: card.created,
        },
      };
    }}
  />
{:else if step.at === 'card'}
  {const chosen = $derived(step.chosen)}
  <RecoveryCard api={driveApi} card={step.card} folder={chosen.store} ondone={() => (step = { at: 'lock', chosen })} />
{:else if step.at === 'lock'}
  {const chosen = $derived(step.chosen)}
  <div {@attach reveal}>
    <Card title="Lock {chosen.name} now">
      <p>
        Its files are encrypted and checked, and only then is the folder removed. Close programs that have files from it
        open.
      </p>
      {#if busy}<p role="status">Locking… {size(done)} of {size(chosen.bytes)}</p>{/if}
      {#if error}<Note status="attention">{error}</Note>{/if}
      <div class="buttons">
        <Button kind="primary" icon="drive-locked" disabled={busy} onclick={() => lockNow(chosen)}>Lock the folder</Button>
        <Button disabled={busy} onclick={leave}>Not now</Button>
      </div>
    </Card>
  </div>
{:else if step.at === 'done'}
  {const chosen = $derived(step.chosen)}
  {const locked = $derived(step.locked)}
  <div {@attach reveal}>
    <Card title={locked.left.length ? `${chosen.name} is only partly locked` : `${chosen.name} is locked`}>
      {#if locked.left.length}
        <Note status="attention">These can still be read. Close what uses them, then lock again with HUTERLOCK.</Note>
        <ul class="paths">
          {#each locked.left.slice(0, 8) as [path, why] (path)}<li>{path} ({why})</li>{/each}
        </ul>
      {/if}
      <p>To open it, start this program, then give your password and code:</p>
      <p class="paths">{locked.program}</p>
      <p>When you're done, press "Lock folder" there.</p>
      <div class="buttons"><Button kind="primary" onclick={leave}>Done</Button></div>
    </Card>
  </div>
{:else}
  <Card title="Folder lock">
    <p>
      Pick a folder to encrypt it. A small program, HUTERLOCK, is put beside it to unlock it and lock it again, with your
      password and authenticator code.
    </p>
    {#if refused}
      <div {@attach reveal}>
        <Note status="attention">{refused.path} can't be locked as it is.</Note>
      </div>
      <ul class="paths">
        {#each refused.reasons as reason (reason)}<li>{reason}</li>{/each}
      </ul>
    {/if}
    {#if error}<Note status="attention">{error}</Note>{/if}
    <div class="buttons"><Button icon="drive-locked" onclick={pick}>Lock a folder</Button></div>
  </Card>
{/if}

<style>
  p {
    color: var(--hu-text-2);
  }

  .paths {
    overflow-wrap: anywhere;
    font-size: var(--hu-size-14);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-3);
  }
</style>
