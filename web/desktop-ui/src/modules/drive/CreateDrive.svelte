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
  import { problem, size, type DriveApi, type NewDrive } from './api';

  interface Props {
    api: DriveApi;
    menus: Menus;
    kind: 'drive' | 'backup';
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

  let { api, menus, kind, path, suggestion, largestFile = null, stick = false, onmake, oncancel }: Props = $props();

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
  /** Whether Hüter has the travelling app, and whether to add it. */
  let hasTravelApp = $state(false);
  let addTravelApp = $state(true);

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
      // The drive is fine without it, and the list of sticks offers it again.
      if (hasTravelApp && addTravelApp) await api.putTravelApp(path).catch(() => {});
    } catch (thrown) {
      error = problem(thrown).text;
    }
    busy = false;
  }
</script>

<form onsubmit={make}>
  <Card title="How it's encrypted">
    <EncryptionPicker {menus} bind:method bind:cipher disabled={busy} />
  </Card>

  <Card title={keyFile ? 'Your key file' : 'Name and password'}>
    <Field
      label={kind === 'drive' ? 'Drive name' : 'Backup name'}
      maxlength={60}
      bind:value={name}
      hint="Anyone who finds the drive can read this name."
    />
    {#if keyFile}
      <KeySetup {api} bind:publicKey />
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
    <p>
      A folder called "{kind === 'drive' ? 'Huter Drive' : 'Huter Backup'}" is added to {path}. Nothing on it is erased or
      changed, and files outside that folder stay unencrypted.
    </p>
    {#if kind === 'backup'}
      <p>Nothing is copied yet. Next you pick the folders to back up.</p>
    {/if}
    {#if largestFile}
      <p>Files over {size(largestFile)} don't fit on this stick because of how it's formatted.</p>
    {/if}
    {#if hasTravelApp}
      <label>
        <input type="checkbox" bind:checked={addTravelApp} disabled={busy} />
        Also add "Open Huter Drive", a small app that opens it on PCs without Hüter
      </label>
    {/if}
    {#if error}<Note status="attention">{error}</Note>{/if}
    <div class="buttons">
      <Button kind="primary" type="submit" icon="drive-locked" disabled={!ready || busy}>
        {busy ? `Making the ${kind}…` : `Make the encrypted ${kind}`}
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

  label {
    display: flex;
    align-items: center;
    gap: var(--hu-space-2);
    min-height: 24px;
  }

  input {
    flex: none;
    width: 18px;
    height: 18px;
    accent-color: var(--hu-accent);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-3);
  }
</style>
