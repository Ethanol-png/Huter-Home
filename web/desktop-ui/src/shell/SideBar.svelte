<script lang="ts">
  import { Icon, Mark, Pill } from '@huter/design-system';

  import { dashboard } from '../lib/dashboard.svelte';
  import { count, toFix } from '../lib/findings';
  import { modules } from '../lib/modules';
  import { href, route, type Page } from '../lib/route.svelte';
</script>

{#snippet item(page: Page, icon: string, title: string, badge = 0, later = false)}
  <li>
    <a href={href(page)} aria-current={route.page === page ? 'page' : undefined}>
      <Icon name={icon} size={18} />
      <span class="title">{title}</span>
      {#if badge > 0}
        <span class="badge" aria-hidden="true">{badge}</span>
        <span class="hu-hidden">, {count(badge, 'thing', 'things')} to fix</span>
      {/if}
      {#if later}<Pill>Later</Pill>{/if}
    </a>
  </li>
{/snippet}

<nav aria-label="Suite">
  <div class="logo">
    <Mark height={34} />
    <div><strong>Hüter</strong><span>Home</span></div>
  </div>
  <p class="heading">Suite</p>
  <ul>
    {@render item('overview', 'home', 'Overview')}
    {#each modules as module (module.id)}
      {@render item(module.id, module.icon, module.title, toFix(dashboard.findings, module.id).length)}
    {/each}
  </ul>
  <ul class="more">
    {@render item('undo', 'undo', 'Undo history')}
    {@render item('help', 'guide', 'Help and guides')}
    {@render item('helper', 'helper', 'Helper', 0, true)}
    {@render item('settings', 'settings', 'Settings')}
  </ul>
  <div class="promise">
    <strong>Free and open source</strong>
    <p>No tracking. Scans and logs stay on this PC.</p>
  </div>
</nav>

<style>
  nav {
    display: flex;
    grid-area: side;
    flex-direction: column;
    padding: 22px 14px 18px;
    overflow-y: auto;
    overscroll-behavior: contain;
    position: relative;
    border-right: 1px solid var(--hu-border);
    background: var(--hu-sidebar);
  }

  .logo {
    display: flex;
    align-items: flex-start;
    gap: 13px;
    padding: 2px 12px 0;
  }

  .logo div {
    display: grid;
    gap: 6px;
    padding-top: 8px;
  }

  .logo strong {
    font: 900 1.75rem / 0.85 var(--hu-font-display);
  }

  .logo span {
    color: var(--hu-accent-text);
    font: 700 0.6875rem / 1 var(--hu-font-display);
    letter-spacing: 0.24em;
    text-transform: uppercase;
  }

  .heading {
    margin: 22px 0 8px;
    padding: 0 12px;
    color: var(--hu-text-3);
    font: 700 0.6875rem / 1.2 var(--hu-font-display);
    letter-spacing: 0.24em;
    text-transform: uppercase;
  }

  ul {
    display: grid;
    gap: 4px;
  }

  .more {
    margin: 14px 0;
    padding-top: 14px;
    border-top: 1px solid var(--hu-border);
  }

  a {
    position: relative;
    display: flex;
    align-items: center;
    gap: 13px;
    min-height: 38px;
    padding: 0 16px 0 17px;
    border-radius: 9px;
    color: var(--hu-text-2);
    font-weight: 500;
    font-size: 0.875rem;
    text-decoration: none;
  }

  a :global(.icon) {
    color: var(--hu-text-3);
  }

  a:hover {
    background: var(--hu-panel);
  }

  a[aria-current] {
    background: var(--hu-raised);
    color: var(--hu-text);
  }

  a[aria-current] :global(.icon) {
    color: var(--hu-accent-text);
  }

  a[aria-current]::before {
    position: absolute;
    left: 0;
    width: 3px;
    height: 20px;
    border-radius: 2px;
    background: var(--hu-accent);
    content: '';
  }

  .title {
    flex: 1;
  }

  .badge {
    display: grid;
    place-items: center;
    min-width: 18px;
    height: 18px;
    padding: 0 5px;
    border-radius: var(--hu-radius-pill);
    background: var(--hu-accent);
    color: var(--hu-on-accent);
    font: 700 0.6875rem / 1 var(--hu-font-display);
  }

  .promise {
    margin-top: auto;
    padding: 14px 12px;
    border-radius: 12px;
    background: var(--hu-raised);
    font-size: 0.75rem;
  }

  .promise strong {
    display: flex;
    align-items: center;
    gap: 7px;
    font-weight: 600;
  }

  .promise strong::before {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--hu-info);
    content: '';
  }

  .promise p {
    max-width: 24ch;
    margin-top: 3px;
    color: var(--hu-text-3);
    line-height: 1.35;
  }

  /* The usual window is not tall: close the gaps, so the whole list shows. */
  @media (max-height: 880px) {
    nav {
      padding-block: 14px 12px;
    }

    .heading {
      margin: 14px 0 6px;
    }

    ul {
      gap: 1px;
    }

    .more {
      margin: 8px 0;
      padding-top: 8px;
    }

    a {
      flex: none;
      min-height: 33px;
    }

    .promise {
      padding-block: 9px;
    }

    .promise p {
      display: none;
    }
  }

  @media (max-width: 760px) {
    nav {
      max-height: 40vh;
      border-right: 0;
      border-bottom: 1px solid var(--hu-border);
    }
  }
</style>
