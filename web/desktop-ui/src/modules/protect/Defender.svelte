<script lang="ts">
  import { Button, Pill, StatusIcon } from '@huter/design-system';
  import { onMount } from 'svelte';

  import type { DefenderView } from '../../lib/bindings/fixes/DefenderView';
  import type { Trouble } from '../../lib/bindings/fixes/Trouble';
  import type { JsonValue } from '../../lib/bindings/serde_json/JsonValue';
  import { dashboard } from '../../lib/dashboard.svelte';
  import { fixes, trouble } from '../../lib/fixes/api';
  import { reveal } from '../../lib/reveal';
  import Confirm from '../clean/Confirm.svelte';

  let view = $state.raw<DefenderView | null>(null);
  let problem = $state.raw<Trouble | null>(null);
  /** What went wrong with one button: the protection or rule, shown with it. */
  let failed = $state.raw<{ at: string; problem: Trouble } | null>(null);
  let busy = $state(false);
  let asked = $state(false);

  async function load() {
    try {
      view = await (await fixes()).defender();
    } catch (reason) {
      problem = trouble(reason);
    }
  }

  async function turnOn(at: string, action: string, params: JsonValue) {
    busy = true;
    problem = null;
    failed = null;
    try {
      await (await fixes()).make(action, params, '');
      void dashboard.refresh();
    } catch (reason) {
      failed = { at, problem: trouble(reason) };
    } finally {
      await load();
      busy = false;
    }
  }

  async function scanOffline() {
    busy = true;
    problem = null;
    failed = null;
    asked = false;
    try {
      await (await fixes()).make('defender.offline-scan', null, '');
      asked = true;
    } catch (reason) {
      failed = { at: 'offline', problem: trouble(reason) };
    } finally {
      busy = false;
    }
  }

  onMount(load);
</script>

{#snippet wentWrong(at: string)}
  {#if failed?.at === at}
    <p class="wrong" role="alert" {@attach reveal}>{failed.problem.title}. {failed.problem.means}</p>
  {/if}
{/snippet}

<section aria-labelledby="defender-title">
  <h2 id="defender-title">Microsoft Defender</h2>
  <p class="note">Windows' own antivirus. Hüter switches its extra protections on, and never off.</p>
  {#if problem}<p role="alert">{problem.title}. {problem.means}</p>{/if}
  {#if view && !view.in_use}
    <p>Another antivirus is in charge of this PC, so these settings do nothing here.</p>
  {:else if view}
    <ul>
      {#each view.protections as item (item.protection)}
        <li>
          <StatusIcon status={item.on ? 'good' : 'attention'} size={20} />
          <div>
            <strong>{item.words.title}</strong>
            <span>{item.words.means}</span>
          </div>
          {#if !item.on}
            <Button onclick={() => turnOn(item.protection, 'defender.turn-on', { protection: item.protection })} disabled={busy}>
              Turn on <span class="hu-hidden">{item.words.title}</span>
            </Button>
          {/if}
          {@render wentWrong(item.protection)}
        </li>
      {/each}
    </ul>
    <details>
      <summary>Extra rules against common attacks</summary>
      <ul>
        {#each view.rules as item (item.rule)}
          <li>
            <StatusIcon status={item.on ? 'good' : 'off'} size={20} />
            <div>
              <strong>{item.words.title} {#if item.recommended}<Pill>Recommended</Pill>{/if}</strong>
              <span>{item.words.means}</span>
            </div>
            {#if !item.on}
              <Button onclick={() => turnOn(item.rule, 'defender.rule', { rule: item.rule })} disabled={busy}>
                Turn on <span class="hu-hidden">{item.words.title}</span>
              </Button>
            {/if}
            {@render wentWrong(item.rule)}
          </li>
        {/each}
      </ul>
    </details>
    <h3>Offline scan</h3>
    <p class="note">For something that keeps coming back. Defender restarts the PC and looks before Windows is fully running.</p>
    {#if asked}
      <p role="status" {@attach reveal}>Windows accepted the request. Your PC restarts, perhaps within a minute. Save your work now.</p>
    {:else}
      <Confirm
        action="Scan before Windows starts"
        warning="Your PC restarts, perhaps within a minute. Save your work first. It takes about 15 minutes. Results appear in Windows Security, not here. If this drive is encrypted with BitLocker, have your recovery key at hand."
        confirm="Restart and scan"
        keep="Not now"
        onconfirm={scanOffline}
        disabled={busy}
      />
    {/if}
    {@render wentWrong('offline')}
  {/if}
</section>

<style>
  section {
    display: grid;
    gap: var(--hu-space-3);
    padding: var(--hu-space-5);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  h2,
  h3 {
    font: 700 1.125rem / 1.35 var(--hu-font-display);
  }

  h3 {
    font-size: 1rem;
  }

  .note {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }

  ul {
    display: grid;
    gap: var(--hu-space-3);
  }

  details ul {
    margin-top: var(--hu-space-3);
  }

  summary {
    cursor: pointer;
  }

  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-3);
  }

  li div {
    display: grid;
    flex: 1 1 220px;
  }

  .wrong {
    flex-basis: 100%;
    color: var(--hu-danger-text);
  }

  li div span {
    color: var(--hu-text-2);
    font-size: var(--hu-size-14);
  }
</style>
