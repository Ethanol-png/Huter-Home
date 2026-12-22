<script lang="ts">
  import { Button } from '@huter/design-system';
  import { tick } from 'svelte';

  interface Props {
    /** What the first button says. */
    action: string;
    /** What will happen, shown before the second click. */
    warning: string;
    /** What the last button says. */
    confirm: string;
    /** What the way out says. */
    keep?: string;
    /** Names the first button where several say the same. */
    label?: string | undefined;
    onconfirm: () => void;
    disabled?: boolean;
  }

  let { action, warning, confirm, keep = 'Keep them', label, onconfirm, disabled = false }: Props = $props();

  let asking = $state(false);
  let box = $state<HTMLElement>();

  async function ask() {
    asking = true;
    await tick();
    box?.focus();
  }
</script>

<!-- For the few things that Hüter can't undo. -->
{#if asking}
  <div class="ask" role="group" aria-label={label ?? action} tabindex="-1" bind:this={box}>
    <p>{warning}</p>
    <Button
      kind="danger"
      onclick={() => {
        asking = false;
        onconfirm();
      }}>{confirm}</Button
    >
    <Button onclick={() => (asking = false)}>{keep}</Button>
  </div>
{:else}
  <Button onclick={ask} {disabled} aria-label={label}>{action}</Button>
{/if}

<style>
  .ask {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-3);
  }

  p {
    flex-basis: 100%;
    color: var(--hu-text);
  }
</style>
