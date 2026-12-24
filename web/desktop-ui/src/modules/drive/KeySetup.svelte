<!-- Makes a post-quantum key file, or takes the public key of one. -->
<script lang="ts">
  import { Button } from '@huter/design-system';

  import Field from './Field.svelte';
  import NewPassword from './NewPassword.svelte';
  import Note from './Note.svelte';
  import { problem, type DriveApi } from './api';

  interface Props {
    api: DriveApi;
    /** Where the drive goes. */
    folder: string;
    publicKey: string;
  }

  let { api, folder, publicKey = $bindable() }: Props = $props();

  const group = $props.id();
  let have = $state(false);
  let passphrase = $state('');
  let strong = $state(false);
  let file = $state('');
  let error = $state('');
  let busy = $state(false);

  async function make() {
    error = '';
    busy = true;
    try {
      const made = await api.makeKey(passphrase, folder);
      if (made) {
        file = made.file;
        publicKey = made.public_key;
        passphrase = '';
      }
    } catch (thrown) {
      error = problem(thrown).text;
    }
    busy = false;
  }

  function change() {
    publicKey = '';
    file = '';
    error = '';
  }
</script>

<fieldset>
  <legend class="hu-hidden">Which key opens the drive</legend>
  <label><input type="radio" name={group} value={false} bind:group={have} onchange={change} /> Make a new key file</label>
  <label>
    <input type="radio" name={group} value={true} bind:group={have} onchange={change} /> Use a public key I already have
  </label>
</fieldset>

{#if have}
  <Field
    label="Public key"
    placeholder="age1pq1…"
    bind:value={publicKey}
    hint="Whoever holds the matching key file can open the drive. Standard age post-quantum keys work."
  />
{:else if file}
  <Note status="good">The key file is saved at {file}. Keep it away from the drive.</Note>
{:else}
  <NewPassword {api} label="Passphrase for the key file" bind:password={passphrase} bind:ready={strong} />
  <div><Button icon="password" disabled={!strong || busy} onclick={make}>Make the key file</Button></div>
{/if}
{#if error}<Note status="attention">{error}</Note>{/if}

<style>
  fieldset {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-3) var(--hu-space-5);
    margin: 0;
    padding: 0;
    border: 0;
  }

  label {
    display: flex;
    align-items: center;
    gap: var(--hu-space-2);
    min-height: 24px;
  }

  input {
    width: 18px;
    height: 18px;
    accent-color: var(--hu-accent);
  }
</style>
