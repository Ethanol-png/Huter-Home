<script lang="ts">
  import { Button } from '@huter/design-system';

  import { needsAuthenticator, needsKeyFile, type Menus } from '../../lib/encryption/menus';
  import Card from './Card.svelte';
  import Field from './Field.svelte';
  import Note from './Note.svelte';
  import { problem, type DriveApi, type DriveInfo, type Unlock } from './api';

  interface Props {
    api: DriveApi;
    menus: Menus;
    folder: string;
    info: DriveInfo;
    kind: 'drive' | 'backup';
    /** Opens it, and goes on to what is in it. */
    onunlock: (unlock: Unlock) => Promise<void>;
    oncancel: () => void;
  }

  let { api, menus, folder, info, kind, onunlock, oncancel }: Props = $props();

  let password = $state('');
  let keyFile = $state('');
  let keyFileName = $state('');
  let passphrase = $state('');
  let code = $state('');
  let setupKey = $state('');
  let remember = $state(true);
  let recoveryCode = $state('');
  let recovering = $state(false);
  /** Whether this PC has the setup key, so that a 6-digit code will do. */
  let trusted = $state(true);
  let busy = $state(false);
  let error = $state('');

  const withKey = $derived(needsKeyFile(info.method));
  const withCode = $derived(needsAuthenticator(info.method));
  const type = $derived(menus.types.find((t) => t.id === info.method)?.label);

  $effect(() => {
    if (!withCode) return;
    void api.isTrusted(folder).then(
      (known) => (trusted = known),
      () => (trusted = false),
    );
  });

  async function readKeyFile(event: Event & { currentTarget: HTMLInputElement }) {
    const file = event.currentTarget.files?.[0];
    // A key file is a few hundred bytes. Anything large is a mistake.
    if (!file || file.size > 100_000) {
      keyFile = '';
      keyFileName = '';
      error = file ? "That file isn't a key file." : '';
      return;
    }
    error = '';
    keyFileName = file.name;
    keyFile = await file.text();
  }

  async function open(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    busy = true;
    error = '';
    const first = recovering
      ? { recovery_code: recoveryCode }
      : withKey
        ? { key_file: keyFile, passphrase }
        : { password };
    const second = recovering || !withCode ? {} : trusted ? { code } : { setup_key: setupKey, remember };
    try {
      await onunlock({ folder, ...first, ...second });
    } catch (thrown) {
      const { code: why, text } = problem(thrown);
      if (why === 'new-pc') trusted = false;
      error = text;
      code = '';
    }
    busy = false;
  }
</script>

<!-- It takes the place of a longer screen, which may be scrolled down. -->
<form onsubmit={open} {@attach (form) => form.scrollIntoView()}>
  <Card title="Open {info.name}">
    <p>{type}. Opening takes a moment, on purpose: it slows down anyone who tries to guess.</p>
    {#if recovering}
      <Field
        label="Recovery code"
        placeholder="XXXXX-XXXXX-XXXXX-XXXXX-XXXXX-XXXXX-XXXXX-XXXXX"
        bind:value={recoveryCode}
        hint="It's on your recovery card. Dashes and small letters don't matter."
      />
    {:else}
      {#if withKey}
        <div class="file">
          <label for="key-file">Key file</label>
          <input id="key-file" type="file" onchange={readKeyFile} />
          {#if keyFileName}<span class="hu-hidden" role="status">{keyFileName} is picked</span>{/if}
        </div>
        <Field label="Passphrase for the key file" secret autocomplete="off" bind:value={passphrase} />
      {:else}
        <Field label="Password" secret autocomplete="current-password" bind:value={password} />
      {/if}
      {#if withCode && trusted}
        <Field
          label="6-digit code from your authenticator app"
          inputmode="numeric"
          autocomplete="one-time-code"
          maxlength={7}
          bind:value={code}
        />
      {:else if withCode}
        <Field
          label="Setup key"
          bind:value={setupKey}
          hint="This PC hasn't opened the {kind} before, so a 6-digit code isn't enough. The setup key is on your recovery card."
        />
        <label class="tick">
          <input type="checkbox" bind:checked={remember} /> Remember this PC, so that a 6-digit code is enough next time
        </label>
      {/if}
    {/if}
    {#if error}<Note status="attention">{error}</Note>{/if}
    <div class="buttons">
      <Button kind="primary" type="submit" icon="lock" disabled={busy}>{busy ? 'Opening…' : `Open the ${kind}`}</Button>
      <Button onclick={oncancel} disabled={busy}>Cancel</Button>
      <Button
        kind="quiet"
        onclick={() => {
          recovering = !recovering;
          error = '';
        }}
      >
        {recovering ? 'Go back' : 'Use the recovery code instead'}
      </Button>
    </div>
  </Card>
</form>

<style>
  p {
    color: var(--hu-text-2);
  }

  .file {
    display: grid;
    gap: 6px;
  }

  .file label {
    font-weight: 600;
    font-size: var(--hu-size-14);
  }

  .file input {
    max-width: 100%;
    min-height: 44px;
  }

  .file input::file-selector-button {
    min-height: 40px;
    margin-right: var(--hu-space-3);
    padding: 0 var(--hu-space-4);
    border: 1.5px solid var(--hu-border-strong);
    border-radius: var(--hu-radius-control);
    background: transparent;
    color: inherit;
    font: 700 0.9375rem / 1 var(--hu-font-display);
    cursor: pointer;
  }

  .tick {
    display: flex;
    align-items: center;
    gap: var(--hu-space-2);
    min-height: 24px;
  }

  .tick input {
    flex: none;
    width: 18px;
    height: 18px;
    accent-color: var(--hu-accent);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-3) var(--hu-space-4);
  }
</style>
