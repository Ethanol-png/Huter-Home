<!-- Wi-Fi, separate networks and filtering. Nothing is sent until the person
     has seen what changes. -->
<script lang="ts">
  import { Button, Select } from '@huter/design-system';

  import { untrack } from 'svelte';

  import type { DnsProvider } from '../../lib/bindings/router/DnsProvider';
  import type { Here } from '../../lib/bindings/router/Here';
  import type { Wishes } from '../../lib/bindings/router/Wishes';
  import { reveal } from '../../lib/reveal';
  import Card from '../drive/Card.svelte';
  import Field from '../drive/Field.svelte';
  import Note from '../drive/Note.svelte';
  import { problem, type RouterApi } from './api';
  import Check from './Check.svelte';
  import type { Act } from './types';
  import { blocking, topic } from './words';

  interface Props {
    api: RouterApi;
    here: Here;
    busy: boolean;
    act: Act;
  }

  let { api, here, busy, act }: Props = $props();

  const PROVIDERS = [
    { value: 'quad9', label: 'Quad9', detail: 'Refuses known dangerous addresses. Run by a non-profit.', tag: 'Recommended' },
    { value: 'cloudflare-security', label: 'Cloudflare, security', detail: 'Refuses known malware addresses.' },
    { value: 'cloudflare-family', label: 'Cloudflare, family', detail: 'Also refuses adult sites.' },
    { value: 'adguard', label: 'AdGuard', detail: 'Refuses ads and trackers.' },
    { value: 'adguard-family', label: 'AdGuard, family', detail: 'Also refuses adult sites.' },
    { value: 'isp', label: "Your internet provider's", detail: 'No filtering.' },
  ] as const satisfies readonly { value: DnsProvider; label: string; detail: string; tag?: string }[];

  // The screen edits a copy, so that a cancelled change leaves nothing behind.
  const fresh = () => structuredClone($state.snapshot(here.wishes)) as Wishes;
  let wishes = $state(fresh());
  let block = $state(untrack(() => here.wishes.block.join('\n')));
  let allow = $state(untrack(() => here.wishes.allow_addresses.join('\n')));
  let plan = $state.raw<string[] | null>(null);
  let error = $state('');

  const lines = (text: string) => text.split('\n').map((line) => line.trim()).filter(Boolean);

  const wanted = (): Wishes => ({
    ...($state.snapshot(wishes) as Wishes),
    block: lines(block),
    allow_addresses: lines(allow),
  });

  async function review(event: SubmitEvent) {
    event.preventDefault();
    error = '';
    plan = null;
    try {
      plan = await api.plan(wanted());
    } catch (thrown) {
      error = problem(thrown).text;
    }
  }

  async function apply() {
    plan = null;
    error = '';
    const wrong = await act(() => api.apply(wanted()));
    if (wrong) {
      error = wrong;
    } else {
      wishes = fresh();
      block = here.wishes.block.join('\n');
      allow = here.wishes.allow_addresses.join('\n');
    }
  }

  const zones = $derived([
    { id: 'guest' as const, title: 'Guest Wi-Fi', about: "Visitors can use the internet but can't reach your PCs and printers." },
    { id: 'smart' as const, title: 'Smart devices', about: "Cameras, TVs and plugs can't reach your PCs. Your PCs can still reach them." },
  ]);
</script>

<form onsubmit={review}>
  {#if here.capabilities.wifi}
    <Card title="Your Wi-Fi">
      <div class="pair">
        <Field label="Wi-Fi name" bind:value={wishes.home.name} />
        <Field
          label="Wi-Fi password"
          secret
          autocomplete="new-password"
          bind:value={wishes.home.password}
          hint={wishes.home.has_password ? 'Leave empty to keep the one there is.' : '12 characters or more.'}
        />
      </div>
      <Field label="Country (two letters)" maxlength={2} bind:value={wishes.country} hint="Which Wi-Fi channels are allowed depends on it." />
    </Card>
  {/if}

  {#each zones as zone (zone.id)}
    <Card title={zone.title}>
      <p>{zone.about}</p>
      <Check label="Turn on the {zone.id === 'guest' ? 'guest' : 'smart-device'} network" bind:checked={wishes[zone.id].on} />
      {#if wishes[zone.id].on}
        {#if here.capabilities.wifi}
          <div class="pair">
            <Field label="{zone.title} name" bind:value={wishes[zone.id].wifi.name} />
            <Field
              label="{zone.title} password"
              secret
              autocomplete="new-password"
              bind:value={wishes[zone.id].wifi.password}
              hint={wishes[zone.id].wifi.has_password ? 'Leave empty to keep the one there is.' : '12 characters or more.'}
            />
          </div>
        {/if}
        <Check label="{zone.title} can use the internet" bind:checked={wishes[zone.id].internet} />
        {#if here.ports.length}
          <fieldset>
            <legend>Network sockets on the router that belong to it</legend>
            {#each here.ports as port (port)}
              <label>
                <input
                  type="checkbox"
                  checked={wishes[zone.id].ports.includes(port)}
                  onchange={(event) => {
                    const list = wishes[zone.id].ports;
                    wishes[zone.id].ports = event.currentTarget.checked ? [...list, port] : list.filter((p) => p !== port);
                  }}
                />
                {port}
              </label>
            {/each}
          </fieldset>
        {/if}
      {/if}
    </Card>
  {/each}

  <Card title="Blocking dangerous websites">
    <Select label="Look up website names with" options={PROVIDERS} bind:value={wishes.dns} />
    {#if wishes.dns !== 'isp'}
      <Check
        label="Encrypt these lookups"
        bind:checked={wishes.encrypted_dns}
        disabled={!here.capabilities.encrypted_dns}
        {...here.capabilities.encrypted_dns ? {} : { hint: 'This router needs the package https-dns-proxy for that.' }}
      />
      <Check label="Also use this for devices that ask someone else" bind:checked={wishes.force_dns} />
    {/if}
    <Check label="Safe search on search engines and video sites" bind:checked={wishes.safe_search} />
    <label class="block">
      <span>Websites to block, one per line</span>
      <textarea rows="4" spellcheck="false" bind:value={block}></textarea>
    </label>
  </Card>

  {#if here.blocklist}
    <Card title="Known criminal networks">
      <Check
        label="Block known criminal networks"
        bind:checked={wishes.block_bad_addresses}
        hint="For every device at home. Once a day the router fetches the DROP list from The Spamhaus Project. It catches networks run by criminals, not every dangerous address."
      />
      {#if here.blocklist.on}<p>{blocking(here.blocklist)}</p>{/if}
      {#if wishes.block_bad_addresses}
        <label class="block">
          <span>Addresses never to block, one per line</span>
          <textarea rows="3" spellcheck="false" bind:value={allow}></textarea>
        </label>
      {/if}
    </Card>
  {/if}

  <Card title="The router itself">
    <Field label="The router's name" bind:value={wishes.name} hint="Letters, digits and dashes." />
    <Check label="Only allow encrypted logins to the router's page" bind:checked={wishes.https_only} />
    {#if here.capabilities.upnp}
      <Check label="Let programs open ports by themselves (UPnP)" bind:checked={wishes.upnp} />
    {/if}
  </Card>

  {#if error}<div {@attach reveal}><Note status="attention">{error}</Note></div>{/if}
  {#if plan}
    <div class="plan" role="group" aria-label="What will change" {@attach reveal}>
      <h2>What will change</h2>
      <ul>
        {#each plan as name (name)}<li>{topic(name)}</li>{/each}
      </ul>
      <p>
        If this PC can't reach the router afterwards, it goes back to how it was by itself within 90 seconds. Changing
        Wi-Fi may disconnect you for a moment.
      </p>
      <div class="buttons">
        <Button kind="primary" disabled={busy} onclick={apply}>Change the router</Button>
        <Button onclick={() => (plan = null)}>Cancel</Button>
      </div>
    </div>
  {:else}
    <div class="buttons"><Button type="submit" kind="primary" disabled={busy}>Review changes</Button></div>
  {/if}
</form>

<style>
  form {
    display: grid;
    gap: var(--hu-space-4);
  }

  p {
    color: var(--hu-text-2);
  }

  .pair {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 280px), 1fr));
    align-items: start;
    gap: var(--hu-space-4);
  }

  fieldset {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-2) var(--hu-space-5);
    border: 0;
    padding: 0;
  }

  legend {
    margin-bottom: var(--hu-space-2);
    font-weight: 600;
    font-size: var(--hu-size-14);
  }

  fieldset label {
    display: flex;
    align-items: center;
    gap: var(--hu-space-2);
  }

  .block {
    display: grid;
    gap: 6px;
  }

  .block span {
    font-weight: 600;
    font-size: var(--hu-size-14);
  }

  textarea {
    padding: var(--hu-space-3) var(--hu-space-4);
    border: 1.5px solid var(--hu-border-strong);
    border-radius: var(--hu-radius-control);
    background: var(--hu-panel);
    color: inherit;
    font: inherit;
    resize: vertical;
  }

  .plan {
    display: grid;
    gap: var(--hu-space-3);
    padding: var(--hu-space-5);
    border: 1.5px solid var(--hu-accent);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  h2 {
    font: 700 1.125rem / 1.35 var(--hu-font-display);
  }

  .plan ul {
    list-style: disc;
    padding-left: var(--hu-space-5);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-3);
  }
</style>
