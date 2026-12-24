<script lang="ts">
  import { Button, Pill, StatusIcon } from '@huter/design-system';
  import { onMount } from 'svelte';

  import type { EventView } from '../../lib/bindings/watch/EventView';
  import type { WatchView } from '../../lib/bindings/watch/WatchView';
  import { pc } from '../../lib/pc/api';
  import { moment } from '../../lib/pc/words';
  import { reveal } from '../../lib/reveal';
  import { href } from '../../lib/route.svelte';
  import { watcher, type WatchApi } from '../../lib/watch/api';
  import Confirm from '../clean/Confirm.svelte';
  import { scan } from './store.svelte';

  let view = $state.raw<WatchView | null>(null);
  let message = $state<string | null>(null);
  let error = $state<string | null>(null);
  let busy = $state(false);
  /** Where the last click was, if not at the top: an event, or the end of the list. */
  let at = $state<string>();

  /** Windows' settings page that deals with a kind of event. */
  const settings: Record<string, { check: string; label: string } | undefined> = {
    'watch.admin.new': { check: 'watch.admin', label: 'Open the list of accounts' },
    'watch.remote-tool.new': { check: 'watch.apps', label: 'Open installed apps' },
    'watch.camera.new': { check: 'watch.camera', label: 'Open camera settings' },
    'watch.microphone.new': { check: 'watch.microphone', label: 'Open microphone settings' },
    'watch.sign-ins.failed': { check: 'watch.sign-ins', label: 'Open Remote Desktop settings' },
  };
  /** Events that are dealt with inside Hüter. */
  const inside: Record<string, { to: string; label: string } | undefined> = {
    'watch.startup.new': { to: href('clean', 'startup'), label: 'See startup items' },
    'watch.busy': { to: href('scan'), label: 'Scan it' },
    'watch.setting.changed': { to: href('protect'), label: 'Open Protect' },
    'watch.download.harmful': { to: href('scan'), label: 'Scan and remove it' },
  };
  const status = { urgent: 'urgent', notice: 'attention', record: 'info' } as const;

  const keyOf = (event: EventView) => event.at + event.about;
  const placed = $derived(
    at === 'list' ? Boolean(view?.events.length) : (view?.events.some((event) => keyOf(event) === at) ?? false),
  );

  async function act(work: (api: WatchApi) => Promise<WatchView>, done: string | null = null, from?: string) {
    at = from;
    busy = true;
    error = null;
    message = null;
    try {
      view = await work(await watcher());
      message = done;
    } catch (reason) {
      error = String(reason);
    } finally {
      busy = false;
    }
  }

  async function open(check: string, from: string) {
    at = from;
    error = null;
    message = null;
    try {
      await (await pc()).openSettings(check);
    } catch (reason) {
      error = String(reason);
    }
  }

  async function scanStick(about: string, from: string) {
    at = from;
    error = null;
    message = null;
    try {
      await scan.startStick(about);
      location.hash = href('scan');
    } catch (reason) {
      error = String(reason);
    }
  }

  const mute = (event: EventView) =>
    act(
      (api) => api.mute(event.about),
      "Hüter won't interrupt you about this again. It still shows up here.",
      keyOf(event),
    );

  onMount(() => void act((api) => api.view()));
</script>

{#snippet outcome()}
  {#if error}<p role="alert" {@attach reveal}>{error}</p>{/if}
  {#if message}<p role="status" {@attach reveal}>{message}</p>{/if}
{/snippet}

{#if !placed}{@render outcome()}{/if}

{#if view}
  <section>
    <h2><StatusIcon status={view.on ? 'good' : 'off'} size={24} />{view.on ? 'Watching' : 'Not watching'}</h2>
    <p>
      {#if view.on}
        While Hüter is open, it looks once a minute for new startup items, administrators, remote-control tools, camera
        and microphone use and new downloads. About once an hour it also looks whether a protection that was on has been
        switched off. It only looks. Microsoft Defender stays on and does the blocking.
      {:else}
        Hüter doesn't look for changes until you switch this on again.
      {/if}
    </p>
    <div class="actions">
      <Button onclick={() => act((api) => api.switch(!view?.on))} disabled={busy}>
        {view.on ? 'Stop watching' : 'Start watching'}
      </Button>
      {#if view.muted > 0}
        <Button kind="quiet" onclick={() => act((api) => api.mute(null))} disabled={busy}>
          Tell me about everything again
        </Button>
      {/if}
    </div>
  </section>

  {#if view.start_with_windows !== null}
    <section>
      <h2>Start with Windows</h2>
      <p>
        {#if view.start_with_windows}
          Hüter starts when you sign in and waits by the clock. Closing the window keeps it watching. To close it
          altogether, right-click its icon there and choose Quit.
        {:else}
          Off. Hüter only runs, and only watches, while you have it open.
        {/if}
      </p>
      <Button onclick={() => act((api) => api.startWithWindows(!view?.start_with_windows))} disabled={busy}>
        {view.start_with_windows ? "Don't start with Windows" : 'Start Hüter with Windows'}
      </Button>
    </section>
  {/if}

  <ul class="events" aria-label="What happened">
    {#each view.events as event (keyOf(event))}
      {const go = $derived(inside[event.kind])}
      {const setting = $derived(settings[event.kind])}
      <li>
        <StatusIcon status={status[event.level]} size={20} />
        <div>
          <strong>{event.title}</strong>
          <span class="when">{moment(event.at)}{#if event.level === 'urgent'} <Pill>Urgent</Pill>{/if}</span>
          <p>{event.means}</p>
          {#if event.level !== 'record'}
            <div class="actions">
              {#if go}<a href={go.to}>{go.label}</a>{/if}
              {#if event.kind === 'watch.stick.new'}<Button onclick={() => scanStick(event.about, keyOf(event))}>Scan it</Button>{/if}
              {#if setting}<Button onclick={() => open(setting.check, keyOf(event))}>{setting.label}</Button>{/if}
              <Button kind="quiet" onclick={() => mute(event)} disabled={busy}>Don't tell me about this again</Button>
            </div>
          {/if}
          {#if at === keyOf(event)}{@render outcome()}{/if}
        </div>
      </li>
    {:else}
      <li>Nothing has happened since Hüter started watching.</li>
    {/each}
  </ul>

  {#if view.events.length > 0}
    <Confirm
      action="Empty this list"
      warning="This removes the list of what happened. It can't be undone."
      confirm="Empty it"
      keep="Keep it"
      onconfirm={() => act((api) => api.forget(), null, 'list')}
      disabled={busy}
    />
    {#if at === 'list'}{@render outcome()}{/if}
  {/if}
{/if}

<style>
  section {
    display: grid;
    justify-items: start;
    gap: var(--hu-space-3);
    margin-bottom: var(--hu-space-4);
    padding: var(--hu-space-5);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  h2 {
    display: flex;
    align-items: center;
    gap: var(--hu-space-3);
    font: 700 1.25rem / 1.3 var(--hu-font-display);
  }

  p {
    max-width: 68ch;
    color: var(--hu-text-2);
  }

  .events {
    margin-bottom: var(--hu-space-4);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  .events li {
    display: flex;
    gap: var(--hu-space-4);
    padding: var(--hu-space-4) var(--hu-space-5);
  }

  .events li + li {
    border-top: 1px solid var(--hu-border);
  }

  li > div {
    display: grid;
    gap: var(--hu-space-2);
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .when {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-3);
  }

  a {
    color: var(--hu-accent-text);
    font-weight: 600;
  }
</style>
