<script lang="ts">
  import { Button } from '@huter/design-system';

  import type { ActionGroup } from '../../lib/bindings/ActionGroup';
  import { date, number, size } from '../../lib/pc/words';
  import Confirm from './Confirm.svelte';
  import { deep } from './deep.svelte';
  import DeepItem from './DeepItem.svelte';

  const GROUPS: { id: ActionGroup; title: string; note: string }[] = [
    {
      id: 'updates',
      title: 'Updates',
      note: "An app update can't be undone, so apps are never ticked for you.",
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
    { id: 'startup-and-apps', title: 'Startup and apps', note: 'Never ticked for you. You can switch each back on.' },
    { id: 'needs-you', title: 'Needs you', note: "Hüter can't do these for you. Nothing here is applied." },
  ];

  const groups = $derived(
    GROUPS.map((group) => ({
      ...group,
      items: (deep.found?.items ?? []).filter((item) => item.fix.group === group.id),
    })).filter((group) => group.items.length > 0),
  );

  const summary = $derived.by(() => {
    const { items, bytes, fixes, updates, startup } = deep.chosen;
    if (items === 0) return 'Nothing ticked';
    const parts = [];
    const some = (count: number, one: string, many: string) => {
      if (count > 0) parts.push(`${number(count)} ${count === 1 ? one : many}`);
    };
    some(fixes, 'fix', 'fixes');
    if (bytes > 0) parts.push(`${size(bytes)} to clear`);
    some(updates, 'app update', 'app updates');
    some(startup, 'start-up change', 'start-up changes');
    return parts.join(', ') || `${number(items)} ticked`;
  });
</script>

{#if deep.found?.incomplete}
  <p class="notice">This isn't everything: a part of the scan was skipped or didn't work.</p>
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
