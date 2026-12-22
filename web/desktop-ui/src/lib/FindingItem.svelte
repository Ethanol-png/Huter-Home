<script lang="ts">
  import { FindingCard } from '@huter/design-system';

  import type { FindingView } from './bindings/FindingView';
  import FixButton from './FixButton.svelte';
  import { href, type Page } from './route.svelte';

  interface Props {
    finding: FindingView;
  }

  let { finding }: Props = $props();

  /** Findings that are dealt with in the app itself. */
  const parts: Record<string, { page: Page; part: string; label: string } | undefined> = {
    'clean.startup': { page: 'clean', part: 'startup', label: 'See startup items' },
    'updates.apps': { page: 'clean', part: 'updates', label: 'See updates' },
    'clean.free-space': { page: 'clean', part: 'junk', label: 'Make room' },
    'clean.speed': { page: 'clean', part: 'speed', label: 'See the speed test' },
    'router.settings': { page: 'router', part: '', label: 'See your router' },
    'scan.last': { page: 'scan', part: '', label: 'Go to Scan & remove' },
  };
  const inside = $derived(finding.words.will_do ? parts[finding.id] : undefined);
</script>

{#snippet actions()}
  {#if inside}
    <a href={href(inside.page, inside.part)}>{inside.label}</a>
  {:else}
    <FixButton {finding} />
  {/if}
{/snippet}

<FindingCard
  status={finding.status}
  title={finding.words.title}
  means={finding.words.means}
  willDo={finding.words.will_do}
  byPerson={finding.fix === null}
  evidence={finding.evidence}
  actions={inside || finding.fix || finding.words.button ? actions : undefined}
/>

<style>
  a {
    color: var(--hu-accent-text);
    font-weight: 600;
  }
</style>
