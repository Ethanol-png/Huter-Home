<script lang="ts">
  import { Button, Pill } from '@huter/design-system';
  import { onMount } from 'svelte';

  import type { Startup } from '../../lib/bindings/pc/Startup';
  import type { StartupItem } from '../../lib/bindings/pc/StartupItem';
  import { dashboard } from '../../lib/dashboard.svelte';
  import { pc } from '../../lib/pc/api';
  import { number } from '../../lib/pc/words';
  import { reveal } from '../../lib/reveal';

  let startup = $state.raw<Startup | null>(null);
  let error = $state<string | null>(null);
  let busy = $state(false);
  /** Which button the error belongs to. Without one, it is told at the top. */
  let at = $state<string>();

  const keyOf = (item: StartupItem) => `${item.source}/${item.name}`;

  async function act(work: () => Promise<Startup | void>, from?: string) {
    at = from;
    busy = true;
    error = null;
    try {
      startup = (await work()) ?? startup;
    } catch (reason) {
      error = String(reason);
    } finally {
      busy = false;
    }
  }

  onMount(() => act(async () => (await pc()).startupItems()));

  const toggle = (item: StartupItem) =>
    act(async () => {
      const changed = await (await pc()).startupSwitch(item.source, item.name, !item.enabled);
      void dashboard.refresh();
      return changed;
    }, keyOf(item));

  const openWindows = () => act(async () => (await pc()).openSettings('clean.startup'), 'windows');

  const own = $derived(startup?.items.filter((item) => !item.needs_admin) ?? []);
  const shared = $derived(startup?.items.filter((item) => item.needs_admin) ?? []);
  /** `Notes.lnk` is only the name of a shortcut. */
  const nameOf = (item: StartupItem) => item.name.replace(/\.(lnk|url)$/i, '');
</script>

{#snippet about(item: StartupItem)}
  <div class="about">
    <h3>
      {nameOf(item)}
      {#if item.slowed_by_ms}<Pill kind="accent">{number(item.slowed_by_ms / 1000, 1)} s slower start</Pill>{/if}
    </h3>
    {#if item.command}<p class="command">{item.command}</p>{/if}
  </div>
{/snippet}

{#snippet wentWrong()}
  <p class="problem" role="alert" {@attach reveal}>{error}</p>
{/snippet}

{#if error && !at}{@render wentWrong()}{/if}

{#if startup}
  <p>
    Switching an app off only stops it from opening by itself. The app stays, and you can switch it back on.
    {#if startup.last_start_ms}Windows last took {number(startup.last_start_ms / 1000)} seconds to start.{/if}
    {#if startup.not_measured}
      Windows doesn't let Hüter see how long each app takes, because that needs administrator rights.
    {/if}
  </p>

  <section aria-label="Your apps">
    <h2>Your apps</h2>
    <ul>
      {#each own as item (keyOf(item))}
        <li>
          {@render about(item)}
          <button
            type="button"
            role="switch"
            aria-checked={item.enabled}
            aria-label="{nameOf(item)} starts with Windows"
            disabled={busy}
            onclick={() => toggle(item)}
          >
            <span class="track"><span></span></span>
            {item.enabled ? 'On' : 'Off'}
          </button>
          {#if error && at === keyOf(item)}{@render wentWrong()}{/if}
        </li>
      {:else}
        <li>None of your own apps start with Windows.</li>
      {/each}
    </ul>
  </section>

  {#if shared.length > 0}
    <section aria-label="For everyone on this PC">
      <h2>For everyone on this PC</h2>
      <p>These need administrator rights. Hüter can't switch them yet, but Windows can.</p>
      <ul>
        {#each shared as item (keyOf(item))}
          <li>
            {@render about(item)}
            <span class="state">{item.enabled ? 'On' : 'Off'}</span>
          </li>
        {/each}
      </ul>
      <Button onclick={openWindows} disabled={busy}>Open Windows' startup list</Button>
      {#if error && at === 'windows'}{@render wentWrong()}{/if}
    </section>
  {/if}
{:else if busy}
  <p>Reading what starts with Windows.</p>
{/if}

<style>
  p {
    max-width: 68ch;
    margin-bottom: var(--hu-space-4);
    color: var(--hu-text-2);
  }

  section {
    margin-bottom: var(--hu-space-5);
  }

  h2 {
    margin-bottom: var(--hu-space-3);
    font: 700 1.125rem / 1.35 var(--hu-font-display);
  }

  ul {
    margin-bottom: var(--hu-space-4);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-4);
    padding: var(--hu-space-3) var(--hu-space-5);
  }

  li + li {
    border-top: 1px solid var(--hu-border);
  }

  .about {
    flex: 1;
    min-width: 0;
  }

  h3 {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-2);
    font: 600 1rem / 1.5 var(--hu-font-body);
    overflow-wrap: anywhere;
  }

  .command {
    max-width: none;
    margin: 0;
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
    overflow-wrap: anywhere;
  }

  .problem {
    flex-basis: 100%;
    margin: 0;
  }

  .state {
    color: var(--hu-text-2);
    font-weight: 600;
  }

  button[role='switch'] {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: 10px;
    min-width: 84px;
    min-height: 32px;
    padding: 0;
    border: 0;
    background: none;
    font-weight: 600;
    cursor: pointer;
  }

  button[role='switch']:disabled {
    opacity: 0.6;
    cursor: progress;
  }

  .track {
    display: inline-flex;
    width: 44px;
    height: 24px;
    padding: 3px;
    border: 1.5px solid var(--hu-border-strong);
    border-radius: var(--hu-radius-pill);
    transition: background-color var(--hu-motion-fast);
  }

  .track span {
    width: 15px;
    height: 15px;
    border-radius: 50%;
    background: var(--hu-border-strong);
    transition: transform var(--hu-motion-fast);
  }

  [aria-checked='true'] .track {
    border-color: transparent;
    background: var(--hu-accent);
  }

  [aria-checked='true'] .track span {
    background: var(--hu-on-accent);
    transform: translateX(20px);
  }

  /* Contrast themes replace all of these colours. */
  @media (forced-colors: active) {
    [aria-checked='true'] .track,
    .track span {
      background: ButtonText;
    }

    [aria-checked='true'] .track span {
      background: ButtonFace;
    }
  }
</style>
