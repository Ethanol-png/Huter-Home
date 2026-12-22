<script lang="ts">
  import { Icon, Mark, Pill } from '@huter/design-system';
  import { getCurrentWindow } from '@tauri-apps/api/window';

  import { inApp } from '../lib/backend';

  let maximized = $state(false);

  $effect(() => {
    if (!inApp) return;
    const current = getCurrentWindow();
    const update = async () => {
      maximized = await current.isMaximized();
    };
    void update();
    const stop = current.onResized(update);
    return () => void stop.then((off) => off());
  });
</script>

<header data-tauri-drag-region>
  <Mark height={17} />
  <strong>Hüter</strong>
  <span>Home security</span>
  {#if !inApp}<Pill>Sample data</Pill>{/if}
  {#if inApp}
    <div class="controls">
      <button type="button" aria-label="Minimise" onclick={() => getCurrentWindow().minimize()}>
        <Icon name="window-minimise" size={16} />
      </button>
      <button
        type="button"
        aria-label={maximized ? 'Restore' : 'Maximise'}
        onclick={() => getCurrentWindow().toggleMaximize()}
      >
        <Icon name={maximized ? 'window-restore' : 'window-maximise'} size={14} />
      </button>
      <button type="button" class="close" aria-label="Close" onclick={() => getCurrentWindow().close()}>
        <Icon name="close" size={16} />
      </button>
    </div>
  {/if}
</header>

<style>
  header {
    display: flex;
    grid-area: title;
    align-items: center;
    gap: 10px;
    height: 38px;
    padding-left: 16px;
    border-bottom: 1px solid var(--hu-border);
    background: var(--hu-titlebar);
    font-size: 0.75rem;
    user-select: none;
  }

  header > :global(*) {
    pointer-events: none;
  }

  strong {
    font: 700 0.8125rem / 1 var(--hu-font-display);
  }

  span {
    color: var(--hu-text-3);
  }

  .controls {
    display: flex;
    height: 100%;
    margin-left: auto;
    pointer-events: auto;
  }

  button {
    display: grid;
    place-items: center;
    width: 46px;
    border: 0;
    background: transparent;
    color: var(--hu-text-2);
  }

  button:hover {
    background: var(--hu-raised);
    color: var(--hu-text);
  }

  button.close:hover {
    background: var(--hu-danger);
    color: var(--hu-on-danger);
  }

  button:focus-visible {
    outline-offset: -3px;
  }
</style>
