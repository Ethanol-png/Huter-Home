<script lang="ts">
  import type { Snippet } from 'svelte';

  import StatusIcon, { type StatusName } from './StatusIcon.svelte';

  interface Props {
    status: StatusName;
    title: string;
    means: string;
    willDo?: string | null;
    /** The person does it, not Hüter. Changes the heading above `willDo`. */
    byPerson?: boolean;
    evidence?: readonly { label: string; value: string }[];
    /** Buttons. */
    actions?: Snippet | undefined;
  }

  let { status, title, means, willDo, byPerson = false, evidence = [], actions }: Props = $props();
</script>

<article>
  <StatusIcon {status} size={24} />
  <div>
    <h2>{title}</h2>
    <h3>What this means</h3>
    <p>{means}</p>
    {#if willDo}
      <h3>{byPerson ? 'What you can do' : "What we'll do"}</h3>
      <p>{willDo}</p>
    {/if}
    {#if evidence.length > 0}
      <details>
        <summary>Details</summary>
        <dl>
          {#each evidence as item, index (index)}
            <dt>{item.label}</dt>
            <dd>{item.value}</dd>
          {/each}
        </dl>
      </details>
    {/if}
    {#if actions}<div class="actions">{@render actions()}</div>{/if}
  </div>
</article>

<style>
  article {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: var(--hu-space-4);
    padding: var(--hu-space-5);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  h2 {
    font: 700 1.125rem / 1.35 var(--hu-font-display);
  }

  h3 {
    margin: var(--hu-space-3) 0 2px;
    color: var(--hu-text-3);
    font: 600 0.8125rem / 1.4 var(--hu-font-body);
  }

  p,
  dd {
    color: var(--hu-text-2);
  }

  details {
    margin-top: var(--hu-space-3);
    font-size: var(--hu-size-14);
  }

  summary {
    cursor: pointer;
  }

  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 4px var(--hu-space-4);
    margin-top: var(--hu-space-2);
  }

  dd {
    overflow-wrap: anywhere;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-3);
    margin-top: var(--hu-space-4);
  }
</style>
