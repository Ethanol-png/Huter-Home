<script lang="ts">
  import { onMount } from 'svelte';
  import { Button } from '@huter/design-system';

  import EncryptionPicker from '../../lib/encryption/EncryptionPicker.svelte';
  import {
    needsAuthenticator,
    needsKeyFile,
    type Cipher,
    type Menus,
    type Method,
  } from '../../lib/encryption/menus';
  import AuthenticatorSetup from './AuthenticatorSetup.svelte';
  import Card from './Card.svelte';
  import Field from './Field.svelte';
  import KeySetup from './KeySetup.svelte';
  import NewPassword from './NewPassword.svelte';
  import Note from './Note.svelte';
  import { problem, size, thisSystem, type DriveApi, type NewDrive } from './api';

  interface Props {
    api: DriveApi;
    menus: Menus;
    kind: 'drive' | 'backup' | 'folder';
    /** For a locked folder: what is in it. */
    holds?: { path: string; files: number; bytes: number; synced_by: string | null };
    /** The stick or folder it goes in. */
    path: string;
    /** A name to start with. */
    suggestion: string;
    /** The largest file the stick can hold, if that is a limit people meet. */
    largestFile?: number | null;
    /** Whether the app that opens it on other PCs can go next to it. */
    stick?: boolean;
    /** Makes it, and goes on to the recovery card. */
    onmake: (made: NewDrive) => Promise<void>;
    oncancel: () => void;
  }

  let { api, menus, kind, path, suggestion, largestFile = null, stick = false, holds, onmake, oncancel }: Props = $props();

  // The place never changes while this form is open.
  // svelte-ignore state_referenced_locally
  let name = $state(suggestion);
  let method = $state<Method>('password-authenticator');
  let cipher = $state<Cipher>('xchacha20-poly1305');
  let password = $state('');
  let strong = $state(false);
  let publicKey = $state('');
  let authenticator = $state(false);
  let busy = $state(false);
  let error = $state('');
  /** Whether this Hüter has the app that goes onto a stick. */
  let hasTravelApp = $state(false);

  onMount(async () => {
    if (stick) hasTravelApp = (await api.travelApp(path).catch(() => null)) !== null;
  });

  const keyFile = $derived(needsKeyFile(method));
  const withCode = $derived(needsAuthenticator(method));
  const ready = $derived(
    name.trim() !== '' &&
      (keyFile ? publicKey.trim() !== '' : strong) &&
      (!withCode || authenticator),
  );

  async function make(event: SubmitEvent) {
    event.preventDefault();
    if (!ready || busy) return;
    busy = true;
    error = '';
    try {
      await onmake({
        folder: path,
        name: name.trim(),
        method,
        cipher,
        ...(keyFile ? { public_key: publicKey.trim() } : { password }),
      });
    } catch (thrown) {
      error = problem(thrown).text;
    }
    busy = false;
  }
</script>

<!-- It takes the place of a longer screen, which may be scrolled down. -->
<form onsubmit={make} {@attach (form) => form.scrollIntoView()}>
  <Card title="How it's encrypted">
    <EncryptionPicker {menus} bind:method bind:cipher disabled={busy} />
  </Card>

  <Card title={keyFile ? 'Your key file' : 'Name and password'}>
    <Field
      label={{ drive: 'Drive name', backup: 'Backup name', folder: 'Name' }[kind]}
      maxlength={60}
      bind:value={name}
      hint={kind === 'folder' ? 'Anyone who finds the locked copy can read this name.' : 'Anyone who finds the drive can read this name.'}
    />
    {#if keyFile}
      <KeySetup {api} folder={path} bind:publicKey />
    {:else}
      <NewPassword {api} label="Password" {name} bind:password bind:ready={strong} />
    {/if}
  </Card>

  {#if withCode}
    <Card title="Your authenticator app">
      <AuthenticatorSetup {api} {name} bind:ready={authenticator} />
    </Card>
  {/if}

  <Card title="What will happen">
    {#if holds}
      <p>
        The {holds.files} {holds.files === 1 ? 'file' : 'files'} ({size(holds.bytes)}) in {holds.path} are encrypted into
        "{path}", and HUTERLOCK is put beside it. First you get a recovery card. The folder isn't touched until you press
        "Lock the folder" after that.
      </p>
      <p>
        While it's unlocked, the files are ordinary files that anyone at this PC can read. Deleting them on locking doesn't
        wipe the disk, so special software may bring back traces.
      </p>
      <p>Hidden and read-only marks on files aren't kept.</p>
      {#if holds.synced_by}
        <Note status="attention">
          This folder is in {holds.synced_by}, which copies unlocked files to the internet and may keep old versions there.
        </Note>
      {/if}
    {:else}
      <p>
        A folder called "{kind === 'drive' ? 'Huter Drive' : 'Huter Backup'}" is added to {path}. Nothing on it is erased or
        changed, and files outside that folder stay unencrypted.
      </p>
      {#if stick && kind === 'drive'}
        <p>Once the drive is made, Hüter offers to move the files already on the stick into it.</p>
      {/if}
      {#if kind === 'backup'}
        <p>Nothing is copied yet. Next you pick the folders to back up.</p>
      {/if}
      {#if largestFile}
        <p>Files over {size(largestFile)} don't fit on this stick because of how it's formatted.</p>
      {/if}
      {#if hasTravelApp}
        <p>
          "Open Huter Drive", a small app, goes next to it. With it and your password, the drive opens on other {thisSystem()}
          PCs that don't have Hüter.
        </p>
      {/if}
    {/if}
    {#if error}<Note status="attention">{error}</Note>{/if}
    <div class="buttons">
      <Button kind="primary" type="submit" icon="drive-locked" disabled={!ready || busy}>
        {kind === 'folder' ? (busy ? 'Setting up…' : 'Set up folder lock') : busy ? `Making the ${kind}…` : `Make the encrypted ${kind}`}
      </Button>
      <Button onclick={oncancel} disabled={busy}>Cancel</Button>
    </div>
  </Card>
</form>

<style>
  form {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--hu-space-4);
  }

  p {
    color: var(--hu-text-2);
    overflow-wrap: anywhere;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-3);
  }
</style>
