<!-- Kinds of sites that some people at home can't open, through the router. -->
<script lang="ts">
  import { Button } from '@huter/design-system';
  import { onMount } from 'svelte';

  import type { FamilyProfile } from '../../lib/bindings/router/FamilyProfile';
  import type { HomeDevice } from '../../lib/bindings/router/HomeDevice';
  import type { Router } from '../../lib/bindings/router/Router';
  import type { SiteCategory } from '../../lib/bindings/router/SiteCategory';
  import { reveal } from '../../lib/reveal';
  import { href } from '../../lib/route.svelte';
  import Card from '../drive/Card.svelte';
  import Field from '../drive/Field.svelte';
  import Note from '../drive/Note.svelte';
  import { problem, routerApi, type RouterApi } from '../router/api';
  import Check from '../router/Check.svelte';

  const KINDS: { id: SiteCategory; title: string }[] = [
    { id: 'adult', title: 'Adult sites' },
    { id: 'gambling', title: 'Gambling' },
    { id: 'social', title: 'Social networks' },
  ];
  const MOST = 4;

  interface Person {
    name: string;
    blocked: Record<SiteCategory, boolean>;
    devices: string[];
  }

  let api = $state.raw<RouterApi>();
  let router = $state.raw<Router>();
  let devices = $state.raw<HomeDevice[]>([]);
  let people = $state<Person[]>([]);
  let error = $state('');
  let busy = $state(false);
  /** True once something was saved: how that went is then told beside the button. */
  let saved = $state(false);
  let saveError = $state('');

  const here = $derived(router?.at === 'here' ? router : null);
  const profiles = $derived(people.map(toProfile));
  const changed = $derived(here !== null && JSON.stringify(profiles) !== JSON.stringify(here.family.map(clean)));
  const chosen = $derived((here?.family ?? []).some((p) => p.blocked.length > 0 && p.devices.length > 0));

  function toProfile(person: Person): FamilyProfile {
    return {
      name: person.name.trim(),
      blocked: KINDS.filter((k) => person.blocked[k.id]).map((k) => k.id),
      devices: [...person.devices],
    };
  }

  function fromProfile(profile: FamilyProfile): Person {
    const blocked = { adult: false, gambling: false, social: false };
    for (const kind of profile.blocked) blocked[kind] = true;
    return { name: profile.name, blocked, devices: [...profile.devices] };
  }

  /** The same order of kinds as on screen, to compare with. */
  function clean(profile: FamilyProfile): FamilyProfile {
    return toProfile(fromProfile(profile));
  }

  const named = (mac: string) => {
    const device = devices.find((d) => d.mac === mac);
    return device?.name ?? device?.host ?? mac;
  };

  /** Seen devices, and any a person has that the router no longer lists. */
  const all = $derived([...new Set([...devices.map((d) => d.mac), ...people.flatMap((p) => p.devices)])]);

  function add() {
    people.push(fromProfile({ name: '', blocked: ['adult', 'gambling'], devices: [] }));
  }

  function give(person: Person, mac: string, mine: boolean) {
    person.devices = mine ? [...person.devices, mac] : person.devices.filter((d) => d !== mac);
  }

  /** Returns what went wrong, or nothing. */
  async function work(job: (api: RouterApi) => Promise<Router>) {
    if (!api) return '';
    busy = true;
    try {
      router = await job(api);
      if (router.at === 'here') {
        people = router.family.map(fromProfile);
        devices = await api.devices();
      }
      return '';
    } catch (thrown) {
      return problem(thrown).text;
    } finally {
      busy = false;
    }
  }

  async function look() {
    error = '';
    error = await work((api) => api.overview());
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    saved = false;
    saveError = '';
    saveError = await work((api) => api.familySave(profiles));
    saved = !saveError;
  }

  onMount(() => {
    void routerApi().then((ready) => {
      api = ready;
      return look();
    });
  });
</script>

{#snippet blocking()}
  {#if router?.at === 'here' && router.family_status?.short_of_memory}
    <Note status="attention">
      Your router doesn't have enough memory for these lists, so nothing is blocked. Choose fewer kinds of sites.
    </Note>
  {:else if router?.at === 'here' && router.family_status?.waiting.length}
    <Note status="info">
      The router is still downloading its lists. Until then these devices can open everything.
    </Note>
  {:else if router?.at === 'here' && router.family_status?.active}
    <Note status="good">Blocking is on.</Note>
  {:else}
    <Note status="attention">Hüter can't tell whether the blocking is working right now.</Note>
  {/if}
{/snippet}

<div class="page">
  {#if error}<Note status="attention">{error}</Note>{/if}

  {#if !router}
    {#if !error}<p role="status">Looking for your router…</p>{/if}
  {:else if router.at === 'none'}
    <Card title="Block kinds of sites">
      <p>This works through your router, for the devices you choose. Set the router up first.</p>
      <a href={href('router')}>Go to Router</a>
    </Card>
  {:else if router.at === 'away'}
    <Note status="attention">{router.why.text}</Note>
    <div><Button disabled={busy} onclick={look}>Try again</Button></div>
  {:else}
    {#if chosen && !saved}{@render blocking()}{/if}

    <form onsubmit={save}>
      {#each people as person, index (index)}
        <Card title={person.name.trim() || `Person ${index + 1}`}>
          <Field label="Name" bind:value={person.name} maxlength={30} />
          <fieldset>
            <legend>Can't open</legend>
            {#each KINDS as kind (kind.id)}
              <Check label={kind.title} bind:checked={person.blocked[kind.id]} />
            {/each}
          </fieldset>
          <fieldset>
            <legend>Their devices</legend>
            {#each all as mac (mac)}
              <Check
                label={named(mac)}
                disabled={people.some((other) => other !== person && other.devices.includes(mac))}
                bind:checked={() => person.devices.includes(mac), (mine) => give(person, mac, mine)}
              />
            {:else}
              <p>The router hasn't seen any device yet.</p>
            {/each}
          </fieldset>
          <div><Button onclick={() => people.splice(index, 1)}>Remove this person</Button></div>
        </Card>
      {/each}

      <div class="buttons">
        <Button disabled={people.length >= MOST} onclick={add}>Add a person</Button>
        <Button type="submit" kind="primary" disabled={busy || !changed || profiles.some((p) => !p.name)}>
          Save to the router
        </Button>
      </div>
      {#if saveError}
        <div {@attach reveal}><Note status="attention">{saveError}</Note></div>
      {:else if saved && chosen}
        <div {@attach reveal}>{@render blocking()}</div>
      {:else if saved && !changed}
        <div {@attach reveal}><Note status="good">Saved to the router.</Note></div>
      {/if}
    </form>

    <p class="quiet">
      Blocking goes by device, on your home network only: mobile data or a VPN gets around it. A phone that changes its
      private Wi-Fi address counts as a new device. The lists are made by HaGeZi and StevenBlack. They can miss sites, or
      block one you want.
    </p>

    <Card title="Also for the family">
      <p>
        <a href={href('router', 'devices')}>Pause a device or give it a bedtime</a>, and
        <a href={href('router', 'wifi')}>set up guest Wi-Fi, safe search and filtering for everyone</a>.
      </p>
    </Card>
  {/if}
</div>

<style>
  .page,
  form {
    display: grid;
    gap: var(--hu-space-4);
  }

  fieldset {
    display: grid;
    gap: var(--hu-space-2);
    border: 0;
    padding: 0;
    margin: var(--hu-space-4) 0;
  }

  legend {
    font-weight: 600;
    margin-bottom: var(--hu-space-2);
  }

  .quiet {
    color: var(--hu-text-2);
    font-size: var(--hu-size-14);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-3);
  }
</style>
