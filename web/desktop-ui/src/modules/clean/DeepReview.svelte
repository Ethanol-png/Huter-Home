<script lang="ts">
  import { Button } from '@huter/design-system';

  import type { ActionGroup } from '../../lib/bindings/ActionGroup';
  import type { DeepItemView } from '../../lib/bindings/deep/DeepItemView';
  import { pc } from '../../lib/pc/api';
  import { date, moment, number, size } from '../../lib/pc/words';
  import Confirm from './Confirm.svelte';
  import { UPKEEP } from './deep-words';
  import { deep } from './deep.svelte';
  import DeepItem from './DeepItem.svelte';

  type Section = ActionGroup | 'upkeep';

  const section = (item: DeepItemView): Section => (UPKEEP.includes(item.step) ? 'upkeep' : item.fix.group);

  const GROUPS: { id: Section; title: string; note: string }[] = [
    {
      id: 'quarantine',
      title: 'Threats',
      note: 'Never ticked for you. A file in quarantine can’t run, and you can bring it back from Scan & remove.',
    },
    {
      id: 'updates',
      title: 'Updates',
      note: "Hüter can't undo an update, so apps are never ticked for you. Windows updates are ticked only where Windows would install them by itself, and drivers never are. A restore point, under Windows upkeep, is made before anything else.",
    },
    {
      id: 'cleanup',
      title: 'Deletions and cleanup',
      note: 'Files wait in the undo history for 7 days before they are gone, except where it says otherwise.',
    },
    {
      id: 'settings',
      title: 'Protection and settings',
      note: 'Each can be switched back in the undo history. Windows may ask for permission.',
    },
    {
      id: 'upkeep',
      title: 'Windows upkeep',
      note: "Windows' own tools do these. None of them is an undo for deleted files or app updates.",
    },
    { id: 'startup-and-apps', title: 'Startup and apps', note: 'Never ticked for you. You can switch each back on.' },
    { id: 'needs-you', title: 'Needs you', note: "Hüter can't do these for you. Nothing here is applied." },
  ];

  const groups = $derived(
    GROUPS.map((group) => ({
      ...group,
      items: (deep.found?.items ?? []).filter((item) => section(item) === group.id),
    })).filter((group) => group.items.length > 0),
  );

  let error = $state<string | null>(null);

  async function openWindowsUpdate() {
    error = null;
    try {
      await (await pc()).openSettings('checkup.windows-update');
    } catch (reason) {
      error = String(reason);
    }
  }

  const summary = $derived.by(() => {
    const { items, bytes, threats, fixes, updates, startup, upkeep } = deep.chosen;
    if (items === 0) return 'Nothing ticked';
    const parts = [];
    const some = (count: number, one: string, many: string) => {
      if (count > 0) parts.push(`${number(count)} ${count === 1 ? one : many}`);
    };
    some(threats, 'file to quarantine', 'files to quarantine');
    some(fixes, 'fix', 'fixes');
    if (bytes > 0) parts.push(`${size(bytes)} to clear`);
    some(updates, 'update', 'updates');
    some(startup, 'start-up change', 'start-up changes');
    some(upkeep, 'Windows task', 'Windows tasks');
    return parts.join(', ') || `${number(items)} ticked`;
  });
</script>

{#if deep.found?.incomplete}
  <p class="notice">This isn't everything: a part of the scan was skipped or didn't work.</p>
{/if}
{#if deep.found?.restore_point}
  <p class="notice">
    Windows has a restore point from {moment(deep.found.restore_point)}. Hüter relies on it, as Windows makes at most one
    a day.
  </p>
{/if}
{#if deep.found?.restart_pending}
  <p class="notice">Windows is waiting for a restart, so its own clean-up, file check and updates aren't offered until then.</p>
{/if}
{#if deep.found?.updates_held}
  <p class="notice">
    {deep.found.updates_held === 'paused'
      ? "Windows updates are paused, so Hüter leaves them alone."
      : "An organisation manages Windows updates on this PC, so Hüter leaves them alone."}
  </p>
{/if}
{#if deep.found?.updates_left.length}
  <p class="notice">
    Only Windows Update can install {deep.found.updates_left.join(', ')}.
    <Button kind="quiet" onclick={openWindowsUpdate}>Open Windows Update</Button>
    {#if error}<span role="alert">{error}</span>{/if}
  </p>
{/if}
{#if deep.found?.not_checked}
  <p class="notice">
    The malware scan couldn't check {number(deep.found.not_checked)}
    {deep.found.not_checked === 1 ? 'file' : 'files'}. Scan &amp; remove lists them.
  </p>
{/if}
{#if deep.found?.saved_at}
  <p class="notice">
    Your choices from {date(deep.found.saved_at.slice(0, 10))} are back.
    <Button kind="quiet" onclick={deep.startFresh}>Start fresh</Button>
  </p>
{/if}

{#each groups as group (group.id)}
  <section aria-labelledby="deep-{group.id}">
    <h2 id="deep-{group.id}">{group.title}</h2>
    <p>{group.note}</p>
    <ul>
      {#each group.items as item (item.key)}
        <DeepItem {item} />
      {/each}
    </ul>
  </section>
{:else}
  <p class="notice">Nothing to clean and nothing that needs you.</p>
{/each}

<div class="bar" role="group" aria-label="Your choice">
  {#if deep.error && deep.at === 'bar'}<p class="problem" role="alert">{deep.error}</p>{/if}
  <p>
    <strong>{summary}</strong>
    <span>
      {#if deep.saved}Saved.{/if} Only what is ticked happens.
    </span>
  </p>
  <Button onclick={deep.scan}>Scan again</Button>
  <Button onclick={deep.save}>Save for later</Button>
  {#if deep.chosen.forGood}
    <Confirm
      action="Apply selected"
      warning="The recycle bin is ticked. What is in it is deleted for good."
      confirm="Apply and empty the bin"
      keep="Back"
      onconfirm={deep.apply}
    />
  {:else}
    <Button kind="primary" onclick={deep.apply} disabled={deep.chosen.items === 0}>Apply selected</Button>
  {/if}
</div>

<style>
  section {
    margin-bottom: var(--hu-space-5);
  }

  h2 {
    font: 700 1.125rem / 1.35 var(--hu-font-display);
  }

  section > p {
    margin-bottom: var(--hu-space-3);
    color: var(--hu-text-2);
    font-size: var(--hu-size-14);
  }

  section > ul {
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  .notice {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-3);
    margin-bottom: var(--hu-space-4);
  }

  .bar {
    position: sticky;
    bottom: -24px;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-3);
    margin-top: var(--hu-space-4);
    padding: var(--hu-space-4);
    border: 1px solid var(--hu-border-strong);
    border-radius: var(--hu-radius-card);
    background: var(--hu-panel);
    box-shadow: 0 -8px 24px rgb(0 0 0 / 25%);
  }

  @media (max-width: 760px) {
    .bar {
      bottom: -16px;
    }
  }

  .bar p {
    flex: 1 1 220px;
  }

  .bar .problem {
    flex-basis: 100%;
  }

  .bar strong {
    display: block;
    font: 700 1.125rem / 1.3 var(--hu-font-display);
    font-variant-numeric: tabular-nums;
  }

  .bar span {
    color: var(--hu-text-2);
    font-size: var(--hu-size-14);
  }
</style>
