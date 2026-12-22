<!-- A short message about what just happened, read out by screen readers. -->
<script lang="ts">
  import { StatusIcon, type StatusName } from '@huter/design-system';
  import type { Snippet } from 'svelte';

  interface Props {
    status: StatusName;
    children: Snippet;
  }

  let { status, children }: Props = $props();
</script>

<div role={status === 'attention' || status === 'urgent' ? 'alert' : 'status'}>
  <StatusIcon {status} />
  <p>{@render children()}</p>
</div>

<style>
  div {
    display: flex;
    gap: var(--hu-space-3);
    padding: var(--hu-space-3) var(--hu-space-4);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-control);
    background: var(--hu-panel);
  }

  p {
    min-width: 0;
    overflow-wrap: anywhere;
  }
</style>
