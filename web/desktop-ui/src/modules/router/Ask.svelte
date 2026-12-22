<!-- A second click for what is hard to take back. -->
<script lang="ts">
  import { Button } from '@huter/design-system';
  import { tick } from 'svelte';

  interface Props {
    action: string;
    warning: string;
    confirm: string;
    onconfirm: () => void;
    disabled?: boolean;
  }

  let { action, warning, confirm, onconfirm, disabled = false }: Props = $props();

  let asking = $state(false);
  let box = $state<HTMLElement>();

  async function ask() {
    asking = true;
    await tick();
    box?.focus();
  }
</script>

{#if asking}
  <div class="ask" role="group" aria-label={action} tabindex="-1" bind:this={box}>
    <p>{warning}</p>
    <Button
      kind="primary"
      {disabled}
      onclick={() => {
        asking = false;
        onconfirm();
      }}>{confirm}</Button
    >
    <Button onclick={() => (asking = false)}>Cancel</Button>
  </div>
{:else}
  <Button onclick={ask} {disabled}>{action}</Button>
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
