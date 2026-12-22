<script lang="ts">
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
  import { problem, size, type DriveApi, type Made } from './api';
  import type { Place } from './place';

  interface Props {
    api: DriveApi;
    menus: Menus;
    place: Place;
    onmade: (made: Made) => void;
    oncancel: () => void;
  }

  let { api, menus, place, onmade, oncancel }: Props = $props();

  // The place never changes while this form is open.
  // svelte-ignore state_referenced_locally
  let name = $state(place.name);
  let method = $state<Method>('password-authenticator');
  let cipher = $state<Cipher>('xchacha20-poly1305');
  let password = $state('');
  let strong = $state(false);
  let publicKey = $state('');
  let authenticator = $state(false);
  let busy = $state(false);
  let error = $state('');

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
      onmade(
        await api.create({
          folder: place.path,
          name: name.trim(),
          method,
          cipher,
          ...(keyFile ? { public_key: publicKey.trim() } : { password }),
        }),
      );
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
      label="Drive name"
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
      A folder called "Huter Drive" is added to {place.path}. Nothing on it is erased or changed, and files outside that
      folder stay unencrypted.
    </p>
    {#if place.largestFile}
      <p>Files over {size(place.largestFile)} don't fit on this stick because of how it's formatted.</p>
    {/if}
    {#if error}<Note status="attention">{error}</Note>{/if}
    <div class="buttons">
      <Button kind="primary" type="submit" icon="drive-locked" disabled={!ready || busy}>
        {busy ? 'Making the drive…' : 'Make the encrypted drive'}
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
