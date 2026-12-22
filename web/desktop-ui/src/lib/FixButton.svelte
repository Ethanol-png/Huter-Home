<script lang="ts">
  import { Button } from '@huter/design-system';

  import type { FindingView } from './bindings/FindingView';
  import type { Trouble } from './bindings/fixes/Trouble';
  import { dashboard } from './dashboard.svelte';
  import { fixes, trouble } from './fixes/api';
  import { pc } from './pc/api';

  let { finding }: { finding: FindingView } = $props();

  let busy = $state(false);
  let done = $state<number | null>(null);
  let message = $state<string | null>(null);
  let problem = $state<Trouble | null>(null);

  async function apply() {
    const fix = finding.fix;
    if (!fix) return;
    busy = true;
    problem = null;
    message = null;
    try {
      const change = await (await fixes()).make(fix.id, fix.params, finding.id, (part) => (done = part));
      message = change ? 'Done. It is in the undo history.' : 'There was nothing to change.';
      void dashboard.refresh();
    } catch (reason) {
      problem = trouble(reason);
    } finally {
      busy = false;
      done = null;
    }
  }

  async function open() {
    problem = null;
    try {
      await (await pc()).openSettings(finding.id);
      dashboard.refreshOnReturn();
    } catch (reason) {
      problem = trouble(reason);
    }
  }

  const label = $derived(finding.words.button ?? 'Turn on');
</script>

{#if finding.fix}
  <Button kind="primary" onclick={apply} disabled={busy}>
    {busy ? (done === null ? 'Working' : `Working, ${Math.round(done * 100)}%`) : label}
  </Button>
{:else if finding.words.button}
  <Button onclick={open}>{finding.words.button}</Button>
{/if}
<span role="status">{message ?? ''}</span>
{#if problem}
  <p role="alert"><strong>{problem.title}.</strong> {problem.means}</p>
  {#if problem.id === 'fix.problem.no-service' && finding.fix}
    <Button onclick={open}>Open Windows settings instead</Button>
  {/if}
{/if}

<style>
  p {
    flex-basis: 100%;
    color: var(--hu-danger-text);
  }
</style>
