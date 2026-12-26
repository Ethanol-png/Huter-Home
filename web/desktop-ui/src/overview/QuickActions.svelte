<script lang="ts">
  import { Icon, Pill } from '@huter/design-system';

  import { modules, type ModuleId } from '../lib/modules';
  import { href } from '../lib/route.svelte';

  interface Action {
    title: string;
    detail: string;
    icon: string;
    module: ModuleId;
    /** The module feature this opens. It has to be ready first. */
    feature: string;
    /** The part of the module's page. */
    part?: string;
  }

  const actions: readonly Action[] = [
    { title: 'Deep Clean', detail: 'One scan, you approve', icon: 'clean', module: 'clean', feature: 'Deep Clean' },
    { title: 'Full scan', detail: 'Checks every file', icon: 'search', module: 'scan', feature: 'Malware and adware scan' },
    { title: 'Update all apps', detail: 'Browsers first', icon: 'updates', module: 'clean', feature: 'App updates in one click' },
    { title: 'Clean junk files', detail: 'You see them first', icon: 'clean', module: 'clean', feature: 'Junk and browser cleanup', part: 'junk' },
    { title: 'Check a password', detail: 'Only 5 hash characters leave', icon: 'password', module: 'passwords', feature: 'Breach check' },
    { title: 'Make an encrypted drive', detail: 'Any USB stick', icon: 'lock', module: 'drive', feature: 'Encrypted USB drive' },
  ];

  const isReady = (action: Action) =>
    modules
      .find((m) => m.id === action.module)
      ?.features.some((f) => f.label === action.feature && f.ready) ?? false;
</script>

<section aria-labelledby="quick-actions">
  <h2 id="quick-actions">Quick actions</h2>
  <ul>
    {#each actions as action (action.title)}
      <li>
        <a href={href(action.module, action.part)}>
          <span class="icon-circle"><Icon name={action.icon} size={17} /></span>
          <span class="text">
            <strong>{action.title}</strong>
            <span class="detail">
              {action.detail}
              {#if !isReady(action)}<Pill>Soon</Pill>{/if}
            </span>
          </span>
        </a>
      </li>
    {/each}
  </ul>
</section>

<style>
  section {
    margin-top: 22px;
  }

  h2 {
    margin-bottom: 9px;
    color: var(--hu-text-3);
    font: 700 0.6875rem / 1.3 var(--hu-font-display);
    letter-spacing: 0.24em;
    text-transform: uppercase;
  }

  ul {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(226px, 1fr));
    gap: 14px;
  }

  a {
    display: flex;
    align-items: center;
    gap: 11px;
    height: 100%;
    min-height: 72px;
    padding: 10px 14px;
    border: 1px solid var(--hu-border);
    border-radius: 14px;
    background: var(--hu-panel);
    color: inherit;
    text-decoration: none;
    transition:
      background-color var(--hu-motion-fast),
      translate var(--hu-motion-fast);
  }

  a:hover {
    background: var(--hu-raised);
  }

  .icon-circle {
    display: grid;
    flex: none;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 50%;
    background: var(--hu-accent);
    color: var(--hu-on-accent);
  }

  .text {
    display: grid;
    gap: 2px;
    color: var(--hu-text-3);
    font-size: 0.75rem;
    line-height: 1.35;
  }

  strong {
    color: var(--hu-text);
    font-weight: 600;
    font-size: 0.875rem;
  }

  .detail {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 2px 8px;
  }

  a:hover {
    translate: 0 -2px;
  }
</style>
