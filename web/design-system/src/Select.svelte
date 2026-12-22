<script lang="ts" module>
  export interface SelectOption<T extends string = string> {
    value: T;
    label: string;
    /** One plain sentence on when to pick this. */
    detail?: string;
    /** Short tag next to the label, such as "Recommended". */
    tag?: string;
    /** Why it can't be picked right now. Leave out if it can. */
    unavailable?: string;
  }
</script>

<script lang="ts" generics="T extends string">
  import Icon from './Icon.svelte';
  import Pill from './Pill.svelte';

  interface Props {
    label: string;
    options: readonly SelectOption<T>[];
    value: T | null;
    placeholder?: string;
    disabled?: boolean;
    onchange?: (value: T) => void;
  }

  let {
    label,
    options,
    value = $bindable(),
    placeholder = 'Choose one',
    disabled = false,
    onchange,
  }: Props = $props();

  const id = $props.id();
  let open = $state(false);
  let active = $state(0);
  let root: HTMLElement;
  let list = $state<HTMLElement>();
  let typed = '';
  let typedAt = 0;

  const selected = $derived(options.find((o) => o.value === value));

  function show() {
    if (disabled || options.length === 0) return;
    active = Math.max(
      0,
      options.findIndex((o) => o.value === value),
    );
    open = true;
  }

  function pick(index: number) {
    const option = options[index];
    if (!option || option.unavailable) return;
    open = false;
    if (option.value === value) return;
    value = option.value;
    onchange?.(option.value);
  }

  function move(to: number) {
    active = Math.min(Math.max(to, 0), options.length - 1);
    list?.children[active]?.scrollIntoView({ block: 'nearest' });
  }

  /** Jumps to the next option that starts with what was typed. */
  function jump(key: string) {
    const now = Date.now();
    typed = now - typedAt > 600 ? key : typed + key;
    typedAt = now;
    const from = typed.length === 1 ? active + 1 : active;
    const order = options.map((_, i) => (from + i) % options.length);
    const match = order.find((i) => options[i]?.label.toLowerCase().startsWith(typed.toLowerCase()));
    if (match !== undefined) move(match);
  }

  function onkeydown(event: KeyboardEvent) {
    const { key } = event;
    if (!open) {
      if (['ArrowDown', 'ArrowUp', 'Enter', ' '].includes(key)) {
        event.preventDefault();
        show();
      }
      return;
    }
    if (key === 'Tab') {
      open = false;
      return;
    }
    const letter = key.length === 1 && key !== ' ' && !event.ctrlKey && !event.metaKey && !event.altKey;
    if (letter) jump(key);
    else if (key === 'ArrowDown') move(active + 1);
    else if (key === 'ArrowUp') move(active - 1);
    else if (key === 'Home') move(0);
    else if (key === 'End') move(options.length - 1);
    else if (key === 'Enter' || key === ' ') pick(active);
    else if (key === 'Escape') open = false;
    else return;
    event.preventDefault();
    event.stopPropagation();
  }
</script>

<svelte:window
  onpointerdown={(event) => {
    if (open && !root.contains(event.target as Node)) open = false;
  }}
/>

<!-- A "select-only combobox" from the ARIA Authoring Practices: focus stays on
     the button and the active option is announced from there. -->
<div class="select" bind:this={root}>
  <span class="label" id="{id}-label">{label}</span>
  <button
    type="button"
    role="combobox"
    aria-haspopup="listbox"
    aria-expanded={open}
    aria-controls="{id}-list"
    aria-labelledby="{id}-label {id}-value"
    aria-activedescendant={open ? `${id}-${active}` : undefined}
    {disabled}
    {onkeydown}
    onclick={() => (open ? (open = false) : show())}
  >
    <span id="{id}-value" class={{ placeholder: !selected }}>{selected?.label ?? placeholder}</span>
    <Icon name="chevron-down" size={16} />
  </button>
  <ul id="{id}-list" role="listbox" aria-labelledby="{id}-label" hidden={!open} bind:this={list}>
    {#each options as option, index (option.value)}
      <!-- Keys are handled on the button, which keeps the focus. -->
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <li
        id="{id}-{index}"
        role="option"
        aria-selected={option.value === value}
        aria-disabled={option.unavailable ? 'true' : undefined}
        class={{ active: index === active }}
        onclick={() => pick(index)}
        onpointermove={() => (active = index)}
      >
        <span class="name">
          {option.label}
          {#if option.tag}<Pill>{option.tag}</Pill>{/if}
          {#if option.value === value}<span class="tick"><Icon name="tick" size={16} /></span>{/if}
        </span>
        {#if option.unavailable ?? option.detail}
          <span class="detail">{option.unavailable ?? option.detail}</span>
        {/if}
      </li>
    {/each}
  </ul>
</div>

<style>
  .select {
    position: relative;
    display: grid;
    gap: 6px;
  }

  .label {
    font-weight: 600;
    font-size: var(--hu-size-14);
  }

  button {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--hu-space-3);
    width: 100%;
    min-height: 44px;
    padding: 0 var(--hu-space-3) 0 var(--hu-space-4);
    border: 1.5px solid var(--hu-border-strong);
    border-radius: var(--hu-radius-control);
    background: var(--hu-panel);
    text-align: left;
    cursor: pointer;
  }

  button:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .placeholder {
    color: var(--hu-text-3);
  }

  ul {
    position: absolute;
    z-index: 10;
    top: calc(100% + 6px);
    right: 0;
    left: 0;
    max-height: 340px;
    padding: 6px;
    overflow-y: auto;
    border: 1px solid var(--hu-border-strong);
    border-radius: var(--hu-radius-control);
    background: var(--hu-panel);
    box-shadow: 0 12px 32px rgb(0 0 0 / 35%);
  }

  ul[hidden] {
    display: none;
  }

  li {
    display: grid;
    gap: 2px;
    padding: 10px 12px;
    border-radius: 6px;
    cursor: pointer;
  }

  li.active {
    background: var(--hu-raised);
    outline: 2px solid var(--hu-focus);
    outline-offset: -2px;
  }

  li[aria-disabled] {
    cursor: not-allowed;
  }

  li[aria-disabled] .name {
    color: var(--hu-text-3);
  }

  .name {
    display: flex;
    align-items: center;
    gap: var(--hu-space-2);
    font-weight: 600;
  }

  .tick {
    margin-left: auto;
    color: var(--hu-accent-text);
  }

  .detail {
    color: var(--hu-text-2);
    font-size: var(--hu-size-14);
  }
</style>
