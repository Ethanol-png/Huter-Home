<script lang="ts" module>
  export type StatusName = 'good' | 'info' | 'unknown' | 'attention' | 'urgent' | 'off';

  const shapes = {
    good: { icon: 'alert-ok', style: 'solid', label: 'Good' },
    info: { icon: 'alert-info', style: 'solid', label: 'Information' },
    attention: { icon: 'alert-notice', style: 'solid', label: 'Needs attention' },
    urgent: { icon: 'alert-urgent', style: 'solid', label: 'Urgent' },
    unknown: { icon: 'help', style: 'line', label: "Couldn't check" },
    off: { icon: 'alert-off', style: 'line', label: 'Not checked' },
  } as const;
</script>

<script lang="ts">
  import Icon from './Icon.svelte';

  interface Props {
    status: StatusName;
    size?: number;
  }

  let { status, size = 20 }: Props = $props();

  const shape = $derived(shapes[status]);
</script>

<!-- Each status has its own shape, so it never depends on colour alone. -->
<span class={status}><Icon name={shape.icon} style={shape.style} {size} label={shape.label} /></span>

<style>
  span {
    display: inline-grid;
    flex: none;
    height: fit-content;
    color: var(--hu-text-3);
  }

  .good,
  .info {
    border-radius: 50%;
    background: radial-gradient(circle, var(--hu-on-info) 55%, transparent 56%);
    color: var(--hu-info);
  }

  .attention {
    border-radius: 50%;
    background: radial-gradient(circle, var(--hu-on-accent) 55%, transparent 56%);
    color: var(--hu-accent);
  }

  .urgent {
    background: linear-gradient(var(--hu-on-danger), var(--hu-on-danger)) center / 50% 70% no-repeat;
    color: var(--hu-danger);
  }
</style>
