<script lang="ts">
  import { StatusIcon } from '@huter/design-system';

  import type { Area } from '../lib/bindings/Area';
  import type { AreaScore } from '../lib/bindings/AreaScore';
  import type { FindingView } from '../lib/bindings/FindingView';
  import { count, needsAction } from '../lib/findings';
  import { href } from '../lib/route.svelte';

  interface Props {
    areas: readonly AreaScore[];
    findings: readonly FindingView[];
  }

  let { areas, findings }: Props = $props();

  /** The name, and the share of the score as `hu_core::Area::weight` has it. */
  const ABOUT: Record<Area, { name: string; share: number }> = {
    protection: { name: 'Protection', share: 30 },
    updates: { name: 'Updates', share: 20 },
    device: { name: 'Device health', share: 15 },
    network: { name: 'Network', share: 15 },
    privacy: { name: 'Privacy and accounts', share: 10 },
    backups: { name: 'Backups', share: 10 },
  };

  const toFix = (area: Area) =>
    findings
      .filter((f) => f.area === area && needsAction(f))
      .toSorted((a, b) => Number(b.status === 'urgent') - Number(a.status === 'urgent'));

  const status = ({ counts, score }: AreaScore) => {
    if (counts.urgent > 0) return 'urgent';
    if (counts.attention > 0) return 'attention';
    if (counts.unknown > 0) return 'unknown';
    return score === null ? 'off' : 'good';
  };
</script>

{#if areas.length > 0}
  <section aria-labelledby="areas">
    <h2 id="areas">Your score, by area</h2>
    <ul>
      {#each areas as area (area.area)}
        {const { name, share } = $derived(ABOUT[area.area])}
        {const wrong = $derived(toFix(area.area))}
        <li>
          <h3>
            <StatusIcon status={status(area)} size={18} />
            {name}
            <span class="score">{area.score ?? '–'}</span>
          </h3>
          {#if wrong.length > 0}
            <ul class="why">
              {#each wrong.slice(0, 3) as finding (finding.id)}
                <li><a href={href('to-fix')}>{finding.words.title}</a></li>
              {/each}
            </ul>
            {#if wrong.length > 3}<p>And {wrong.length - 3} more.</p>{/if}
          {:else if area.score !== null}
            <p>{count(area.counts.good, 'check is', 'checks are')} fine.</p>
          {/if}
          {#if area.counts.unknown > 0}
            <p>{count(area.counts.unknown, 'check', 'checks')} couldn't be completed, so it isn't counted.</p>
          {:else if area.score === null}
            <p>Not checked yet, so it isn't counted.</p>
          {/if}
          <p class="share">{share}% of the score</p>
        </li>
      {/each}
    </ul>
  </section>
{/if}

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

  section > ul {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(226px, 1fr));
    gap: 14px;
  }

  section > ul > li {
    display: flex;
    flex-direction: column;
    gap: var(--hu-space-2);
    min-width: 0;
    padding: var(--hu-space-4);
    border: 1px solid var(--hu-border);
    border-radius: 14px;
    background: var(--hu-panel);
  }

  h3 {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-2);
    font: 600 0.875rem / 1.4 var(--hu-font-body);
  }

  .score {
    margin-left: auto;
    font: 900 1.5rem / 1 var(--hu-font-display);
    font-variant-numeric: tabular-nums;
  }

  p,
  .why {
    color: var(--hu-text-2);
    font-size: var(--hu-size-14);
    overflow-wrap: anywhere;
  }

  a {
    color: var(--hu-text);
    text-decoration-color: var(--hu-border-strong);
    text-underline-offset: 3px;
  }

  .share {
    margin-top: auto;
    color: var(--hu-text-3);
    font-size: 0.75rem;
  }
</style>
