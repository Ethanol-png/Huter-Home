<script lang="ts">
  import { Button, FindingCard } from '@huter/design-system';

  import type { FindingView } from './bindings/FindingView';
  import { dashboard } from './dashboard.svelte';
  import { pc } from './pc/api';
  import { href, type Page } from './route.svelte';

  interface Props {
    finding: FindingView;
  }

  let { finding }: Props = $props();

  let error = $state<string | null>(null);

  /** Findings that are dealt with in the app itself. */
  const parts: Record<string, { page: Page; part: string; label: string } | undefined> = {
    'clean.startup': { page: 'clean', part: 'startup', label: 'See startup items' },
    'clean.free-space': { page: 'clean', part: 'junk', label: 'Make room' },
    'clean.speed': { page: 'clean', part: 'speed', label: 'See the speed test' },
    'router.settings': { page: 'router', part: '', label: 'See your router' },
    'scan.last': { page: 'scan', part: '', label: 'Go to Scan & remove' },
  };
  const inside = $derived(finding.words.will_do ? parts[finding.id] : undefined);

  async function open() {
    error = null;
    try {
      await (await pc()).openSettings(finding.id);
      dashboard.refreshOnReturn();
    } catch (reason) {
      error = String(reason);
    }
  }
</script>

{#snippet actions()}
  {#if inside}<a href={href(inside.page, inside.part)}>{inside.label}</a>{/if}
  {#if finding.words.button}<Button onclick={open}>{finding.words.button}</Button>{/if}
  {#if error}<p role="alert">{error}</p>{/if}
{/snippet}

<FindingCard
  status={finding.status}
  title={finding.words.title}
  means={finding.words.means}
  willDo={finding.words.will_do}
  byPerson={finding.fix === null}
  evidence={finding.evidence}
  actions={inside || finding.words.button ? actions : undefined}
/>

<style>
  a {
    color: var(--hu-accent-text);
    font-weight: 600;
  }
</style>
