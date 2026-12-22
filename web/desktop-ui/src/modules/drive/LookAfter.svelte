<!-- Changing the password and recovery code of an open drive or backup. -->
<script lang="ts">
  import { Button } from '@huter/design-system';
  import type { Snippet } from 'svelte';

  import { needsKeyFile } from '../../lib/encryption/menus';
  import Card from './Card.svelte';
  import NewPassword from './NewPassword.svelte';
  import type { DriveApi, DriveInfo } from './api';

  interface Props {
    api: DriveApi;
    title: string;
    info: DriveInfo;
    readOnly: boolean;
    busy: boolean;
    /** Resolves to whether it worked. */
    onpassword: (password: string) => Promise<boolean>;
    onnewcode: () => void;
    /** More buttons, before these. */
    buttons?: Snippet;
    children: Snippet;
  }

  let { api, title, info, readOnly, busy, onpassword, onnewcode, buttons, children }: Props = $props();

  let changing = $state(false);
  let password = $state('');
  let strong = $state(false);

  async function change() {
    if (!(await onpassword(password))) return;
    password = '';
    changing = false;
  }
</script>

<Card {title}>
  <div class="buttons">
    {@render buttons?.()}
    {#if !readOnly}
      {#if !needsKeyFile(info.method)}
        <Button disabled={busy} aria-expanded={changing} onclick={() => (changing = !changing)}>Change the password</Button>
      {/if}
      <Button disabled={busy} onclick={onnewcode}>Make a new recovery code</Button>
    {/if}
  </div>
  {#if changing}
    <NewPassword {api} label="New password" name={info.name} bind:password bind:ready={strong} />
    <div><Button kind="primary" disabled={!strong || busy} onclick={change}>Change it</Button></div>
  {/if}
  <p>{@render children()}</p>
</Card>

<style>
  .buttons {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-3);
  }

  p {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }
</style>
