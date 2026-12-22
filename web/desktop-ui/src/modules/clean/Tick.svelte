<script lang="ts">
  interface Props {
    checked: boolean;
    /** Some, but not all. */
    partly?: boolean;
    disabled?: boolean;
    label: string;
    onchange: (checked: boolean) => void;
  }

  let { checked, partly = false, disabled = false, label, onchange }: Props = $props();
</script>

<input
  type="checkbox"
  aria-label={label}
  {checked}
  indeterminate={partly}
  {disabled}
  onchange={(event) => onchange(event.currentTarget.checked)}
/>

<style>
  input {
    flex: none;
    width: 20px;
    height: 20px;
    margin: 2px 0 0;
    accent-color: var(--hu-accent);
    cursor: pointer;
  }

  input:disabled {
    cursor: not-allowed;
  }
</style>
