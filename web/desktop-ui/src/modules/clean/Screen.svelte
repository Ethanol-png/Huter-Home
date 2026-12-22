<script lang="ts">
  import { StatusIcon } from '@huter/design-system';

  import { dashboard } from '../../lib/dashboard.svelte';
  import { href, route } from '../../lib/route.svelte';
  import Apps from './Apps.svelte';
  import BigFiles from './BigFiles.svelte';
  import DeepClean from './DeepClean.svelte';
  import DiskMap from './DiskMap.svelte';
  import Duplicates from './Duplicates.svelte';
  import { job } from './job.svelte';
  import Junk from './Junk.svelte';
  import Speed from './Speed.svelte';
  import Startup from './Startup.svelte';
  import ThisPc from './ThisPc.svelte';
  import Updates from './Updates.svelte';

  const PARTS = [
    { id: '', title: 'Deep Clean', screen: DeepClean },
    { id: 'junk', title: 'Junk', screen: Junk },
    { id: 'big-files', title: 'Big files', screen: BigFiles },
    { id: 'duplicates', title: 'Duplicates', screen: Duplicates },
    { id: 'map', title: 'Disk map', screen: DiskMap },
    { id: 'apps', title: 'Apps', screen: Apps },
    { id: 'startup', title: 'Startup items', screen: Startup },
    { id: 'speed', title: 'Speed test', screen: Speed },
    { id: 'this-pc', title: 'This PC', screen: ThisPc },
    { id: 'updates', title: 'App updates', screen: Updates },
  ] as const;

  const GOES_TO: Record<string, string | undefined> = {
    'clean.free-space': 'junk',
    'clean.startup': 'startup',
    'clean.speed': 'speed',
    'clean.drive-health': 'this-pc',
    'clean.battery': 'this-pc',
    'clean.devices': 'this-pc',
    'updates.apps': 'updates',
  };

  const part = $derived(PARTS.find((p) => p.id === route.part) ?? PARTS[0]);
  const Part = $derived(part.screen);
  const health = $derived(dashboard.findings.filter((f) => f.module === 'clean'));
</script>

{#if health.length > 0}
  <ul class="health" aria-label="How this PC is doing">
    {#each health as finding (finding.id)}
      {const goesTo = $derived(GOES_TO[finding.id])}
      <li>
        <StatusIcon status={finding.status} size={20} />
        <div>
          <strong>
            {#if goesTo === undefined}
              {finding.words.label ?? finding.words.title}
            {:else}
              <a href={href('clean', goesTo)}>{finding.words.label ?? finding.words.title}</a>
            {/if}
          </strong>
          <span>{finding.words.short ?? finding.words.title}</span>
        </div>
      </li>
    {/each}
  </ul>
{/if}

<nav aria-label="Clean and speed up">
  <ul>
    {#each PARTS as { id, title } (id)}
      <li>
        <a href={href('clean', id)} aria-current={id === part.id ? 'page' : undefined}>{title}</a>
      </li>
    {/each}
  </ul>
</nav>

<div class="part">
  <Part />
</div>
<p class="hu-hidden" role="status">{job.label ?? ''}</p>

<style>
  .health {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
    overflow: hidden;
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-panel);
  }

  .health li {
    display: flex;
    gap: var(--hu-space-3);
    padding: var(--hu-space-4);
    /* Lines between neighbours only, however the tiles wrap. */
    box-shadow:
      1px 0 0 var(--hu-border),
      0 1px 0 var(--hu-border);
  }

  .health strong,
  .health span {
    display: block;
    font-size: var(--hu-size-14);
    line-height: 1.4;
  }

  .health strong {
    font-weight: 600;
  }

  .health span {
    color: var(--hu-text-3);
    overflow-wrap: anywhere;
  }

  .health a {
    color: inherit;
    text-decoration-color: var(--hu-border-strong);
    text-underline-offset: 3px;
  }

  nav {
    margin: var(--hu-space-5) 0 var(--hu-space-4);
    border-bottom: 1px solid var(--hu-border);
  }

  nav ul {
    display: flex;
    flex-wrap: wrap;
    gap: 0 var(--hu-space-5);
  }

  nav a {
    display: block;
    padding: 10px 2px;
    border-bottom: 3px solid transparent;
    color: var(--hu-text-2);
    font: 700 0.9375rem / 1.3 var(--hu-font-display);
    text-decoration: none;
  }

  nav a:hover {
    color: var(--hu-text);
  }

  nav a[aria-current] {
    border-color: var(--hu-accent);
    color: var(--hu-text);
  }

  .part {
    max-width: 960px;
  }
</style>
