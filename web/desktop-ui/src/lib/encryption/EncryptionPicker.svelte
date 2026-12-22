<!--
  The two encryption menus. Use this wherever something gets encrypted, so that
  the choices, and what they promise, are the same everywhere.
-->
<script lang="ts">
  import { Icon, Select, type SelectOption } from '@huter/design-system';

  import type { Choice, Cipher, Menus, Method } from './menus';

  interface Props {
    menus: Menus;
    method: Method;
    cipher: Cipher;
    disabled?: boolean;
  }

  let { menus, method = $bindable(), cipher = $bindable(), disabled = false }: Props = $props();

  function options<Id extends string>(choices: readonly Choice<Id>[]): SelectOption<Id>[] {
    return choices.map(({ id, label, detail, tag }) => ({
      value: id,
      label,
      detail,
      ...(tag ? { tag } : {}),
    }));
  }

  const type = $derived(menus.types.find((c) => c.id === method));
  const chosen = $derived(menus.ciphers.find((c) => c.id === cipher));
</script>

<div class="picker">
  <div class="menus">
    <Select label="Encryption type" options={options(menus.types)} bind:value={method} {disabled} />
    <Select label="Cipher" options={options(menus.ciphers)} bind:value={cipher} {disabled} />
  </div>
  {#if type}
    <dl aria-live="polite">
      <div>
        <dt><Icon name="shield-ok" size={18} />What it protects against</dt>
        <dd>{type.protects}</dd>
      </div>
      <div>
        <dt><Icon name="info" size={18} />Good to know</dt>
        <dd>{type.limit}</dd>
      </div>
      {#if chosen}
        <div>
          <dt><Icon name="lock" size={18} />{chosen.label}</dt>
          <dd>{chosen.protects} {chosen.limit}</dd>
        </div>
      {/if}
    </dl>
  {/if}
</div>

<style>
  .picker,
  dl {
    display: grid;
    gap: var(--hu-space-4);
  }

  .menus {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 280px), 1fr));
    gap: var(--hu-space-4);
  }

  dl {
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 230px), 1fr));
    padding: var(--hu-space-4);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-control);
    background: var(--hu-panel);
    font-size: var(--hu-size-14);
  }

  dt {
    display: flex;
    align-items: center;
    gap: var(--hu-space-2);
    font-weight: 600;
  }

  dd {
    margin-top: 4px;
    color: var(--hu-text-2);
  }
</style>
