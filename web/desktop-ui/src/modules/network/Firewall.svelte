<script lang="ts">
  import { onMount } from 'svelte';
  import { Button, Pill, Select } from '@huter/design-system';

  import type { OwnRule } from '../../lib/bindings/network/OwnRule';
  import { reveal } from '../../lib/reveal';
  import Card from '../drive/Card.svelte';
  import Field from '../drive/Field.svelte';
  import Note from '../drive/Note.svelte';
  import type { NetworkApi, Protection } from './api';
  import { country, isAddress, sentence } from './words';

  let { api }: { api: NetworkApi } = $props();

  let now = $state.raw<Protection>();
  let codes = $state.raw<string[]>([]);
  let busy = $state(false);
  let error = $state('');
  /** Which button `error` came from, so that it shows beside it. */
  let at = $state('');
  let safeDns = $state(true);
  let wanted = $state<string | null>(null);
  let listName = $state('');
  let list = $state('');

  const label = (rule: OwnRule) => (rule.country ? country(rule.country) : rule.label);
  const countries = $derived(
    codes.map((code) => ({ value: code, label: country(code) })).sort((a, b) => a.label.localeCompare(b.label, 'en')),
  );
  const addresses = $derived(
    list
      .split(/[\n,;]+/)
      .map((line) => line.trim())
      .filter(Boolean),
  );
  const wrong = $derived(addresses.find((a) => !isAddress(a)));
  const off = $derived(busy || !now?.ready);

  async function run(job: () => Promise<Protection>, from = '') {
    busy = true;
    error = '';
    at = from;
    try {
      now = await job();
    } catch (thrown) {
      error = sentence(thrown);
      // Part of it may have worked.
      now = await api.protection().catch(() => now);
    }
    busy = false;
  }

  onMount(async () => {
    await run(() => api.protection());
    codes = await api.countries();
  });

  /** The buttons that are on the screen. An error of any other goes to the top. */
  const places = $derived(
    now
      ? ['travel', 'lockdown', 'country', 'list', ...now.networks.map((n) => n.id), ...now.rules.map((r) => r.key)]
      : [],
  );

  function blockList(event: SubmitEvent) {
    event.preventDefault();
    if (!listName.trim() || !addresses.length || wrong) return;
    void run(async () => {
      const after = await api.block({
        kind: 'addresses',
        name: listName.trim(),
        addresses: addresses.map((a) => a.replaceAll(' ', '')),
      });
      listName = list = '';
      return after;
    }, 'list');
  }
</script>

{#snippet wentWrong(from: string)}
  {#if error && at === from}<div {@attach reveal}><Note status="attention">{error}</Note></div>{/if}
{/snippet}

{#if error && !places.includes(at)}<Note status="attention">{error}</Note>{/if}
{#if now && !now.ready}
  <Note status="info">The Hüter service isn't running, so nothing can be changed here. Installing Hüter again puts it back.</Note>
{/if}

{#if now}
  <Card title="Travel mode">
    {#snippet aside()}{#if now?.travelling}<Pill kind="accent">On</Pill>{/if}{/snippet}
    <p>
      For hotels, trains and cafés. The network you're on counts as public, and no other device on a public network can connect to this PC or its
      shared folders. Ending it puts everything back as it was.
    </p>
    {#if now.travelling}
      <div><Button disabled={off} onclick={() => run(() => api.travel(false, false), 'travel')}>End travel mode</Button></div>
    {:else}
      <label>
        <input type="checkbox" bind:checked={safeDns} />
        <span>
          Also look names up with Quad9, which blocks dangerous sites.
          <span class="small">
            Quad9, a Swiss foundation, then sees which sites this PC looks up, instead of the hotel. If the hotel's sign-in page doesn't open, end
            travel mode, sign in, and turn it on again.
          </span>
        </span>
      </label>
      <div><Button kind="primary" disabled={off} onclick={() => run(() => api.travel(true, safeDns), 'travel')}>Turn travel mode on</Button></div>
    {/if}
    {@render wentWrong('travel')}
  </Card>

  <Card title="Your networks">
    {#each now.networks as network (network.id)}
      <div class="row">
        <span class="about">
          <strong>{network.name}</strong>
          <span class="small">
            {#if network.kind === 'work'}Run by an employer or school, who decides about it.
            {:else if network.kind === 'public'}Public: Windows hides this PC from other devices.
            {:else}Private: other devices at home can find this PC and use what it shares.{/if}
          </span>
        </span>
        {#if network.kind === 'private'}
          <Button disabled={off} onclick={() => run(() => api.setKind(network.id, 'public'), network.id)}>Make it public</Button>
        {:else if network.kind === 'public' && !now.travelling}
          <Button disabled={off} onclick={() => run(() => api.setKind(network.id, 'private'), network.id)}>Make it private</Button>
        {/if}
      </div>
      {@render wentWrong(network.id)}
    {:else}
      <p>This PC isn't connected to a network.</p>
    {/each}
    <div class="row">
      <span class="about">
        <strong>Lock down</strong> {#if now.locked_down}<Pill kind="accent">On</Pill>{/if}
        <span class="small">No device can connect to this PC on any network, at home either. Browsing still works.</span>
      </span>
      {#if now.locked_down}
        <Button disabled={off} onclick={() => run(() => api.lockDown(false), 'lockdown')}>End lock-down</Button>
      {:else if now.refuses_all.public && now.refuses_all.private && now.refuses_all.work}
        <span>Already on, but not because of Hüter</span>
      {:else}
        <Button disabled={off} onclick={() => run(() => api.lockDown(true), 'lockdown')}>Lock down</Button>
      {/if}
    </div>
    {@render wentWrong('lockdown')}
  </Card>

  <Card title="Blocked by you">
    <p>These rules are in Windows' own firewall, in the group “Hueter Home”. Hüter never touches rules it didn't make.</p>
    <ul>
      {#each now.rules as rule (rule.key)}
        <li class="row">
          <span class="about">
            <strong>{label(rule)}</strong>
            <span class="small">{rule.app ?? (rule.country ? 'Every address registered there' : 'A list of addresses')}</span>
          </span>
          <Button disabled={off} aria-label="Unblock {label(rule)}" onclick={() => run(() => api.unblock(rule.key), rule.key)}>Unblock</Button>
          {#if error && at === rule.key}<div class="wide" {@attach reveal}><Note status="attention">{error}</Note></div>{/if}
        </li>
      {:else}
        <li>Nothing yet. You can block an app under “Apps”.</li>
      {/each}
    </ul>
  </Card>

  <Card title="Block a country or a list">
    <p>
      This stops connections, not people: attackers often use computers in other countries. It can break websites and updates that use servers
      there.
    </p>
    <div class="pick">
      <Select label="Country" options={countries} bind:value={wanted} />
      <Button
        disabled={off || !wanted}
        onclick={() => run(() => (wanted ? api.block({ kind: 'country', country: wanted }) : api.protection()), 'country')}
        >Block this country</Button
      >
    </div>
    {@render wentWrong('country')}
    <form onsubmit={blockList}>
      <Field label="Name of the list" bind:value={listName} maxlength={60} />
      <div class="field">
        <label for="network-list">Addresses, one per line</label>
        <textarea
          id="network-list"
          rows="4"
          spellcheck="false"
          bind:value={list}
          aria-invalid={wrong ? 'true' : undefined}
          aria-describedby="network-list-note"></textarea>
        <p id="network-list-note" class="small">{wrong ? `“${wrong}” isn't an address.` : 'For example 203.0.113.7 or 203.0.113.0-203.0.113.255. Up to 5,000.'}</p>
      </div>
      <div><Button type="submit" disabled={off || !listName.trim() || !addresses.length || !!wrong}>Block these addresses</Button></div>
      {@render wentWrong('list')}
    </form>
  </Card>
{:else if !error}
  <p role="status">Reading Windows' firewall…</p>
{/if}

<style>
  p {
    color: var(--hu-text-2);
  }

  ul {
    display: grid;
    gap: var(--hu-space-3);
  }

  .row,
  .pick {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-3) var(--hu-space-4);
  }

  .pick {
    align-items: end;
  }

  .wide {
    flex-basis: 100%;
  }

  .about {
    flex: 1 1 260px;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .small {
    display: block;
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
    font-weight: 400;
  }

  label:has(input) {
    display: flex;
    align-items: flex-start;
    gap: var(--hu-space-3);
  }

  input[type='checkbox'] {
    flex: none;
    width: 20px;
    height: 20px;
    margin-top: 2px;
    accent-color: var(--hu-info);
  }

  form {
    display: grid;
    gap: var(--hu-space-4);
    max-width: 520px;
  }

  .field {
    display: grid;
    gap: 6px;
  }

  .field label {
    font-weight: 600;
    font-size: var(--hu-size-14);
  }

  textarea {
    width: 100%;
    padding: var(--hu-space-3) var(--hu-space-4);
    border: 1.5px solid var(--hu-border-strong);
    border-radius: var(--hu-radius-control);
    background: var(--hu-panel);
    font-family: var(--hu-font-mono);
    font-size: var(--hu-size-14);
  }
</style>
