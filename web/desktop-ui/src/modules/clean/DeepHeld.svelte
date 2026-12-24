<script lang="ts">
  import { Button, StatusIcon } from '@huter/design-system';

  import { deep } from './deep.svelte';
</script>

<!-- It waits for an answer, so it takes the focus. -->
<section aria-labelledby="deep-held" tabindex="-1" {@attach (box) => box.focus()}>
  <h2 id="deep-held">
    <StatusIcon status="attention" size={24} />
    There is no restore point
  </h2>
  <p>Hüter stopped before changing anything.</p>
  <p role="alert">{deep.noRestorePoint}</p>
  <p>
    You can stop here, put that right and apply again. Or go on without a restore point: everything else you ticked
    happens, and there is no restore point to take Windows' settings and system files back to.
    {#if deep.chosen.forGood}That includes emptying the recycle bin, for good.{/if}
  </p>
  <div class="actions">
    <Button kind="primary" onclick={deep.stayUnchanged}>Stop, change nothing</Button>
    <Button onclick={deep.goOnWithout}>Continue without a restore point</Button>
  </div>
</section>

<style>
  section {
    display: grid;
    gap: var(--hu-space-3);
    padding: var(--hu-space-6);
    border: 1px solid var(--hu-border-strong);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  h2 {
    display: flex;
    align-items: center;
    gap: var(--hu-space-3);
    font: 700 1.25rem / 1.3 var(--hu-font-display);
  }

  p {
    max-width: 62ch;
    color: var(--hu-text-2);
  }

  [role='alert'] {
    color: var(--hu-text);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-3);
  }
</style>
