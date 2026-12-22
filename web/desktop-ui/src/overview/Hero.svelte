<script lang="ts">
  import { Button, Pill, ScoreRing, StatusIcon } from '@huter/design-system';

  import type { Dashboard } from '../lib/bindings/Dashboard';
  import { count, headlines, shortList, toFix, type Headline } from '../lib/findings';
  import { href } from '../lib/route.svelte';

  interface Props {
    dashboard: Dashboard | null;
    error: string | null;
    busy: boolean;
    refresh: () => void;
  }

  let { dashboard, error, busy, refresh }: Props = $props();

  const AREAS = ['Protection', 'Updates', 'Device health', 'Network', 'Privacy and accounts', 'Backups'];

  const overview = $derived(dashboard?.overview);
  const fixes = $derived(toFix(dashboard?.findings ?? []).length);
  const list = $derived(shortList(dashboard?.findings ?? [], 6));

  const headline: Headline = $derived.by(() => {
    if (error !== null) {
      return { badge: 'Not checked', kind: 'muted', title: "The check didn't finish." };
    }
    return overview
      ? headlines[overview.verdict]
      : { badge: 'Checking', kind: 'muted', title: 'Looking at this PC.' };
  });

  const summary = $derived.by(() => {
    if (error !== null) return `Nothing was changed. The reason given was: ${error}`;
    if (!overview) return 'This only reads settings. It changes nothing.';
    const parts: string[] = [];
    if (fixes > 0) parts.push(`${count(fixes, 'thing', 'things')} could be safer on this PC.`);
    const unknown = overview.counts.unknown;
    if (unknown > 0) parts.push(`${count(unknown, 'check', 'checks')} couldn't be completed.`);
    if (overview.verdict === 'not-checked' && unknown === 0) {
      parts.push('The checks are still being built. A score appears here once they are in.');
    }
    if (parts.length === 0) parts.push('Nothing to fix.');
    return parts.join(' ');
  });
</script>

<section aria-label="Your home today" aria-busy={busy}>
  <ScoreRing
    score={overview?.score ?? null}
    urgent={overview?.verdict === 'needs-you'}
    caption="Safety score"
  />
  <div class="summary">
    <Pill kind={headline.kind}>{headline.badge}</Pill>
    <h2>{headline.title}</h2>
    <p>{summary}</p>
    <div class="actions">
      {#if fixes > 0}
        <a class="primary" href={href('to-fix')}>See {count(fixes, 'thing', 'things')} to fix</a>
      {/if}
      <Button icon="updates" onclick={refresh} disabled={busy}>
        {busy ? 'Checking' : 'Check again'}
      </Button>
    </div>
  </div>
  <ul>
    {#each list as finding (finding.id)}
      <li>
        <StatusIcon status={finding.status} size={19} />
        <div>
          <strong>{finding.words.label ?? finding.words.title}</strong>
          {#if finding.words.short}<span>{finding.words.short}</span>{/if}
        </div>
      </li>
    {:else}
      {#each AREAS as area (area)}
        <li>
          <StatusIcon status="off" size={19} />
          <div><strong>{area}</strong><span>Not checked yet</span></div>
        </li>
      {/each}
    {/each}
  </ul>
  <p class="strip" aria-hidden="true">Free · Open source</p>
</section>

<style>
  section {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) minmax(240px, 284px) 34px;
    align-items: center;
    overflow: hidden;
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-panel);
  }

  section > :global(.ring) {
    margin: 36px 37px;
  }

  .summary {
    display: grid;
    justify-items: start;
    padding: 24px 24px 24px 0;
  }

  h2 {
    margin-top: 6px;
    font: 900 2rem / 1.15 var(--hu-font-display);
  }

  p {
    margin-top: 6px;
    color: var(--hu-text-2);
    font-size: 0.875rem;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    margin-top: 20px;
  }

  .primary {
    display: inline-grid;
    place-items: center;
    min-height: 42px;
    padding: 0 28px;
    border-radius: var(--hu-radius-control);
    background: var(--hu-accent);
    color: var(--hu-on-accent);
    font: 700 0.9375rem / 1 var(--hu-font-display);
    text-decoration: none;
  }

  .primary:hover {
    background: var(--hu-accent-hover);
  }

  ul {
    display: grid;
    gap: 2px;
    margin: 16px 0;
    padding-left: 23px;
    border-left: 1px solid var(--hu-border);
  }

  li {
    display: flex;
    align-items: center;
    gap: 9px;
  }

  li div {
    display: grid;
    min-width: 0;
    font-size: 0.75rem;
    line-height: 1.25;
  }

  li strong {
    overflow: hidden;
    font-weight: 600;
    font-size: 0.8125rem;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  li span {
    color: var(--hu-text-3);
  }

  .strip {
    display: grid;
    align-self: stretch;
    place-items: center;
    margin: 0;
    background: var(--hu-accent);
    color: var(--hu-on-accent);
    font: 700 0.6875rem / 1 var(--hu-font-display);
    letter-spacing: 0.22em;
    text-transform: uppercase;
    writing-mode: sideways-lr;
  }

  @media (max-width: 1180px) {
    section {
      grid-template-columns: auto minmax(0, 1fr) 34px;
    }

    .strip {
      grid-row: 1 / 3;
      grid-column: 3;
    }

    ul {
      grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
      grid-column: 1 / 3;
      margin: 0 24px;
      padding: 16px 0 20px;
      border-top: 1px solid var(--hu-border);
      border-left: 0;
    }
  }

  @media (max-width: 760px) {
    section {
      grid-template-columns: minmax(0, 1fr);
    }

    section > :global(.ring) {
      margin: 24px 24px 0;
    }

    .summary,
    ul {
      grid-column: 1;
      margin: 0 24px;
    }

    .strip {
      display: none;
    }
  }
</style>
