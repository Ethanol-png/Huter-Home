<script lang="ts">
  // The mark beside what a scan came to. It lands, and a ring runs out from it.
  import { StatusIcon, type StatusName } from '@huter/design-system';

  let { status }: { status: StatusName } = $props();
</script>

<span class={['verdict', status]}><StatusIcon {status} size={30} /></span>

<style>
  .verdict {
    --colour: var(--hu-info);

    position: relative;
    display: inline-grid;
  }

  .urgent {
    --colour: var(--hu-danger);
  }

  @media (prefers-reduced-motion: no-preference) {
    .verdict {
      animation: land 500ms cubic-bezier(0.2, 1.6, 0.4, 1) backwards;
    }

    .verdict::after {
      position: absolute;
      inset: 0;
      border: 2px solid var(--colour);
      border-radius: 50%;
      content: '';
      opacity: 0;
      pointer-events: none;
      animation: ring 800ms ease-out 180ms 2;
    }
  }

  @keyframes land {
    from {
      scale: 0;
      rotate: -90deg;
    }
  }

  @keyframes ring {
    from {
      opacity: 0.9;
    }

    to {
      scale: 3;
      opacity: 0;
    }
  }
</style>
