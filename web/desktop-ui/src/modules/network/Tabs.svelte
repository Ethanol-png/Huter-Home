<!-- One row of tabs. Arrow keys move between them. -->
<script lang="ts" generics="T extends string">
  interface Props {
    label: string;
    tabs: readonly { id: T; label: string; count?: number }[];
    active: T;
    /** Before the id of a tab's panel: `<prefix>-<id>`. */
    prefix: string;
  }

  let { label, tabs, active = $bindable(), prefix }: Props = $props();
  let row: HTMLElement;

  function move(event: KeyboardEvent) {
    const now = tabs.findIndex((t) => t.id === active);
    const last = tabs.length - 1;
    const to = { ArrowRight: now === last ? 0 : now + 1, ArrowLeft: now === 0 ? last : now - 1, Home: 0, End: last }[event.key];
    const tab = to === undefined ? undefined : tabs[to];
    if (!tab) return;
    event.preventDefault();
    active = tab.id;
    row.querySelectorAll<HTMLElement>('[role=tab]')[to ?? 0]?.focus();
  }
</script>

<div role="tablist" aria-label={label} tabindex="-1" bind:this={row} onkeydown={move}>
  {#each tabs as tab (tab.id)}
    <button
      type="button"
      role="tab"
      id="{prefix}-{tab.id}-tab"
      aria-selected={tab.id === active}
      aria-controls={tab.id === active ? `${prefix}-${tab.id}` : undefined}
      tabindex={tab.id === active ? 0 : -1}
      onclick={() => (active = tab.id)}
    >
      {tab.label}
      {#if tab.count}<span class="count"><span class="hu-hidden">, </span>{tab.count} new</span>{/if}
    </button>
  {/each}
</div>

<style>
  div {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-2);
  }

  button {
    display: inline-flex;
    align-items: center;
    gap: var(--hu-space-2);
    min-height: 40px;
    padding: 0 var(--hu-space-4);
    border: 1.5px solid var(--hu-border);
    border-radius: var(--hu-radius-pill);
    background: var(--hu-panel);
    color: var(--hu-text-2);
    font: 600 var(--hu-size-14) / 1 var(--hu-font-body);
    cursor: pointer;
  }

  button:hover {
    background: var(--hu-raised);
  }

  [aria-selected='true'] {
    border-color: var(--hu-accent);
    background: var(--hu-accent);
    color: var(--hu-on-accent);
  }

  [aria-selected='true']:hover {
    background: var(--hu-accent-hover);
  }

  .count {
    padding: 4px 7px;
    border-radius: var(--hu-radius-pill);
    background: var(--hu-badge);
    color: var(--hu-on-info);
    font-size: var(--hu-size-12);
  }
</style>
