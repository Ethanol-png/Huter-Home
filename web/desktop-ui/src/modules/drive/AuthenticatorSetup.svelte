<script lang="ts">
  import { Button } from '@huter/design-system';

  import Field from './Field.svelte';
  import Note from './Note.svelte';
  import { problem, type DriveApi } from './api';

  interface Props {
    api: DriveApi;
    /** The drive's name, shown in the authenticator app. */
    name: string;
    /** True once the app has shown a right code. */
    ready: boolean;
  }

  let { api, name, ready = $bindable() }: Props = $props();

  let setup = $state<{ qr_svg: string; setup_key: string }>();
  let code = $state('');
  let error = $state('');

  async function start() {
    error = '';
    code = '';
    ready = false;
    try {
      setup = await api.setupStart(name);
    } catch (thrown) {
      error = problem(thrown).text;
    }
  }

  async function confirm() {
    error = '';
    try {
      await api.setupConfirm(code);
      ready = true;
    } catch (thrown) {
      error = problem(thrown).text;
    }
  }
</script>

{#if ready}
  <Note status="good">Your authenticator app is set up.</Note>
{:else if !setup}
  <p>Use Google Authenticator, or any other app that shows 6-digit codes.</p>
  <div><Button icon="two-factor" onclick={start}>Show the QR code</Button></div>
  {#if error}<Note status="attention">{error}</Note>{/if}
{:else}
  <div class="setup">
    <img src="data:image/svg+xml,{encodeURIComponent(setup.qr_svg)}" alt="QR code for your authenticator app" />
    <div class="steps">
      <p>1. In the app, add an account and scan this code. If you can't scan it, type this setup key instead:</p>
      <code>{setup.setup_key}</code>
      <Field
        label="2. Type the 6-digit code it shows"
        inputmode="numeric"
        autocomplete="one-time-code"
        maxlength={7}
        bind:value={code}
        {error}
      />
      <div class="buttons">
        <Button disabled={code.replaceAll(' ', '').length !== 6} onclick={confirm}>Check the code</Button>
        <Button kind="quiet" onclick={start}>Start again</Button>
      </div>
    </div>
  </div>
{/if}

<style>
  p {
    color: var(--hu-text-2);
  }

  .setup {
    display: grid;
    grid-template-columns: 200px minmax(0, 1fr);
    gap: var(--hu-space-5);
  }

  .steps {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--hu-space-3);
    align-content: start;
  }

  /* White edges are part of a QR code: phones need them, in both themes. */
  img {
    width: 200px;
    height: 200px;
    border-radius: var(--hu-radius-control);
    background: #fff;
  }

  code {
    font: 600 1rem / 1.5 var(--hu-font-mono);
    overflow-wrap: anywhere;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-4);
  }

  @media (max-width: 760px) {
    .setup {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
