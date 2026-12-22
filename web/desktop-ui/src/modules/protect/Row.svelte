<script lang="ts">
  import { Button, StatusIcon } from '@huter/design-system';

  import type { FindingView } from '../../lib/bindings/FindingView';
  import { pc } from '../../lib/pc/api';

  let { finding }: { finding: FindingView } = $props();

  let error = $state<string | null>(null);

  async function open() {
    error = null;
    try {
      await (await pc()).openSettings(finding.id);
    } catch (reason) {
      error = String(reason);
    }
  }
</script>

<li>
  <details>
    <summary>
      <StatusIcon status={finding.status} size={20} />
      <strong>{finding.words.label ?? finding.words.title}</strong>
      <span class="short">{finding.words.short ?? ''}</span>
    </summary>
    <div>
      <p>{finding.words.means}</p>
      {#if finding.words.will_do}<p>{finding.words.will_do}</p>{/if}
      {#if finding.evidence.length > 0}
        <dl>
          {#each finding.evidence as { label, value }, index (index)}
            <dt>{label}</dt>
            <dd>{value}</dd>
          {/each}
        </dl>
      {/if}
      {#if finding.words.button}<Button onclick={open}>{finding.words.button}</Button>{/if}
      {#if error}<p role="alert">{error}</p>{/if}
    </div>
  </details>
</li>

<style>
  li + :global(li) {
    border-top: 1px solid var(--hu-border);
  }

  summary {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px var(--hu-space-3);
    padding: var(--hu-space-3) var(--hu-space-5);
    cursor: pointer;
    list-style: none;
  }

  summary:hover {
    background: var(--hu-raised);
  }

  strong {
    flex: 0 1 260px;
    font-weight: 600;
  }

  .short {
    color: var(--hu-text-2);
  }

  div {
    display: grid;
    justify-items: start;
    gap: var(--hu-space-3);
    max-width: 68ch;
    padding: 0 var(--hu-space-5) var(--hu-space-4) 56px;
    color: var(--hu-text-2);
  }

  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 4px var(--hu-space-4);
    font-size: var(--hu-size-14);
  }

  dd {
    overflow-wrap: anywhere;
  }
</style>
