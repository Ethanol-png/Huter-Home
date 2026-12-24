<!-- Firmware updates, the way back, and forgetting the router. -->
<script lang="ts">
  import { Button } from '@huter/design-system';

  import type { Here } from '../../lib/bindings/router/Here';
  import type { UpdateReady } from '../../lib/bindings/router/UpdateReady';
  import type { UpdateStep } from '../../lib/bindings/router/UpdateStep';
  import type { Versions } from '../../lib/bindings/router/Versions';
  import { reveal } from '../../lib/reveal';
  import Card from '../drive/Card.svelte';
  import Field from '../drive/Field.svelte';
  import Note from '../drive/Note.svelte';
  import { problem, type RouterApi } from './api';
  import Ask from './Ask.svelte';
  import type { Act } from './types';
  import { reason, topic, when } from './words';

  interface Props {
    api: RouterApi;
    here: Here;
    busy: boolean;
    act: Act;
  }

  let { api, here, busy, act }: Props = $props();

  const STEPS: Record<UpdateStep, string> = {
    'saving-backup': 'Saving a copy of the settings on this PC…',
    sending: 'Sending the new software to the router…',
    'router-is-checking': 'The router checks it…',
    writing: "Writing. Don't unplug the router.",
    restarting: 'The router is restarting. This takes a few minutes.',
  };

  let versions = $state.raw<Versions | null>(null);
  let ready = $state.raw<UpdateReady | null>(null);
  let password = $state('');
  let label = $state('');
  let percent = $state<number | null>(null);
  let step = $state<UpdateStep | null>(null);
  let done = $state('');
  let error = $state('');
  let working = $state(false);
  /** What went wrong with going back (to which copy) or forgetting, shown there. */
  let failed = $state.raw<{ at: number | 'forget'; text: string }>();

  async function change(at: number | 'forget', work: () => Promise<Here | Awaited<ReturnType<RouterApi['forget']>>>) {
    failed = undefined;
    const text = await act(work as () => ReturnType<RouterApi['forget']>);
    if (text) failed = { at, text };
  }

  async function run(work: () => Promise<void>) {
    working = true;
    error = '';
    try {
      await work();
    } catch (thrown) {
      error = problem(thrown).text;
    } finally {
      working = false;
      percent = null;
      step = null;
    }
  }

  const look = () =>
    run(async () => {
      versions = await api.firmwareLook();
      ready = null;
    });

  const download = (event: SubmitEvent) => {
    event.preventDefault();
    void run(async () => {
      percent = 0;
      ready = await api.firmwarePrepare(password, (share) => (percent = share));
      password = '';
    });
  };

  const install = () =>
    run(async () => {
      const text = await act(async () => {
        const result = await api.firmwareInstall(label, (next) => (step = next));
        done = result.agent_is_back
          ? `The router runs the new version. A copy of the old settings is at ${result.backup}.`
          : `The router runs the new version, but Hüter's package didn't come back. Set it up again. The old settings are saved at ${result.backup}.`;
        ready = null;
        versions = null;
        label = '';
        return result.router;
      });
      error = text ?? '';
    });
</script>

<Card title="Router software">
  <p>Your router runs OpenWrt {here.version}. Hüter installs only files that OpenWrt has signed, for this exact model.</p>
  {#if here.vpn.devices.length}
    <p>An update removes the VPN software. Afterwards, install it again under Away from home.</p>
  {/if}
  {#if error}<div {@attach reveal}><Note status="attention">{error}</Note></div>{/if}
  {#if done}<Note status="good">{done}</Note>{/if}
  {#if step}
    <p role="status">{STEPS[step]}</p>
  {:else if ready}
    <Note status="info">OpenWrt {ready.version} for your {ready.model} is downloaded and checked.</Note>
    {#if ready.label}
      <Field label="Type what the label under the router says" bind:value={label} hint="For example: {ready.label}" />
    {/if}
    <p>Keep the router plugged in until it is back. The internet is off for a few minutes.</p>
    <div>
      <Button kind="primary" disabled={working || (ready.label !== null && !label.trim())} onclick={install}>
        Install it now
      </Button>
    </div>
  {:else if versions?.update}
    <Note status="info">OpenWrt {versions.newest} is available. You have {versions.now}.</Note>
    <form onsubmit={download}>
      <Field
        label="The router's main password"
        secret
        autocomplete="current-password"
        bind:value={password}
        hint="This PC's own login may not install software."
      />
      <div><Button type="submit" kind="primary" disabled={working || !password}>Download and check</Button></div>
    </form>
    {#if percent !== null}
      <progress max="100" value={percent} aria-label="Download"></progress>
    {/if}
  {:else}
    {#if versions}<Note status="good">OpenWrt {versions.now} is the newest version.</Note>{/if}
    <div><Button disabled={working} onclick={look}>{working ? 'Asking OpenWrt…' : 'Look for an update'}</Button></div>
  {/if}
</Card>

<Card title="Go back">
  <p>Before each change the router saves a copy of its settings. Going back is also saved, so it can be undone.</p>
  <ul class="list">
    {#each here.backups as backup (backup.id)}
      <li>
        <span>
          <strong>{reason(backup.reason)}</strong>
          <span class="quiet">{when(backup.at)} · {backup.topics.map(topic).join(', ')}</span>
        </span>
        <Ask
          action="Go back to this"
          warning="The router returns to how it was before this change, and to everything after it."
          confirm="Go back"
          disabled={busy}
          onconfirm={() => change(backup.id, () => api.goBack(backup.id))}
        />
        {#if failed?.at === backup.id}
          <div class="wrong" {@attach reveal}><Note status="attention">{failed.text}</Note></div>
        {/if}
      </li>
    {:else}
      <li>Nothing has been changed yet.</li>
    {/each}
  </ul>
</Card>

<Card title="Disconnect">
  <p>Hüter forgets how to reach this router. The router keeps its settings.</p>
  <p>
    Installing a newer version of this app doesn't update Hüter's package on the router. To give the router the newer one,
    forget it here and set it up again.
  </p>
  <div>
    <Ask
      action="Forget this router"
      warning="To manage it again you need its main password."
      confirm="Forget it"
      disabled={busy}
      onconfirm={() => change('forget', () => api.forget())}
    />
  </div>
  {#if failed?.at === 'forget'}<div {@attach reveal}><Note status="attention">{failed.text}</Note></div>{/if}
</Card>

<style>
  form {
    display: grid;
    gap: var(--hu-space-4);
  }

  p {
    color: var(--hu-text-2);
  }

  progress {
    width: 100%;
    accent-color: var(--hu-accent);
  }

  .list {
    display: grid;
    gap: var(--hu-space-3);
  }

  .list li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--hu-space-3);
  }

  .wrong {
    flex-basis: 100%;
  }

  .quiet {
    display: block;
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }
</style>
