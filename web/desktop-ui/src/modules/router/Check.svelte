<!-- A tick box with its words. -->
<script lang="ts">
  interface Props {
    label: string;
    checked: boolean;
    disabled?: boolean;
    hint?: string;
  }

  let { label, checked = $bindable(), disabled = false, hint }: Props = $props();

  const id = $props.id();
</script>

<div>
  <label>
    <input type="checkbox" bind:checked {disabled} aria-describedby={hint ? id : undefined} />
    {label}
  </label>
  {#if hint}<p {id}>{hint}</p>{/if}
</div>

<style>
  label {
    display: flex;
    align-items: center;
    gap: var(--hu-space-3);
    min-height: 32px;
  }

  input {
    width: 18px;
    height: 18px;
    flex: none;
    accent-color: var(--hu-accent);
  }

  p {
    margin-left: calc(18px + var(--hu-space-3));
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }
</style>
