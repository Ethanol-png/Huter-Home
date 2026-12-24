<script lang="ts">
  import { Icon, NumberTag, Pill } from '@huter/design-system';

  import type { FindingView } from '../lib/bindings/FindingView';
  import { count, toFix } from '../lib/findings';
  import { modules, type ModuleEntry } from '../lib/modules';
  import { href } from '../lib/route.svelte';

  interface Props {
    findings: readonly FindingView[];
  }

  let { findings }: Props = $props();

  // Privacy has its own screen, but no card: the design has eight.
  const cards = $derived(
    modules.filter((m) => m.id !== 'privacy').map((module) => ({ module, now: state(module) })),
  );

  function state(module: ModuleEntry): { dot: 'ok' | 'fix' | 'off'; text: string } {
    const own = findings.filter((f) => f.module === module.id);
    const fixes = toFix(own).length;
    const unknown = own.filter((f) => f.status === 'unknown').length;
    if (fixes > 0) return { dot: 'fix', text: `${count(fixes, 'thing', 'things')} to fix` };
    if (unknown > 0) return { dot: 'off', text: `${count(unknown, 'check', 'checks')} not completed` };
    if (own.length > 0) return { dot: 'ok', text: `${count(own.length, 'check', 'checks')}, all clear` };
    return module.features.some((f) => f.ready)
      ? { dot: 'off', text: 'Not checked yet' }
      : { dot: 'off', text: 'Being built' };
  }
</script>

<section aria-labelledby="your-suite">
  <div class="heading">
    <h2 id="your-suite">Your suite</h2>
    <p>Every module in one free app</p>
  </div>
  <ul class="cards">
    {#each cards as { module, now }, index (module.id)}
      <li class="card">
        <div class="top"><NumberTag number={index + 1} /><Icon name={module.icon} size={18} /></div>
        <h3>{module.title}</h3>
        <p class="state {now.dot}">{now.text}</p>
        <ul class="features">
          {#each module.features as feature (feature.label)}
            <li class={{ soon: !feature.ready }}>
              {feature.label}
              {#if !feature.ready}<Pill>{feature.pill ?? 'Soon'}</Pill>{/if}
            </li>
          {/each}
        </ul>
        <a href={href(module.id)} aria-label="Open {module.title}">
          Open <Icon name="arrow-right" size={13} />
        </a>
      </li>
    {/each}
  </ul>
</section>

<style>
  section {
    margin-top: 22px;
  }

  .heading {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    margin-bottom: 8px;
    color: var(--hu-text-3);
    font-size: 0.75rem;
  }

  h2 {
    font: 700 0.6875rem / 1.3 var(--hu-font-display);
    letter-spacing: 0.24em;
    text-transform: uppercase;
  }

  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(270px, 1fr));
    gap: 14px;
  }

  .card {
    position: relative;
    display: flex;
    flex-direction: column;
    min-height: 212px;
    padding: 15px 15px 12px;
    border: 1px solid var(--hu-border);
    border-radius: 14px;
    background: var(--hu-card);
    transition: background-color var(--hu-motion-fast);
  }

  .card:hover {
    background: var(--hu-raised);
  }

  .top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-right: 4px;
    color: var(--hu-text-3);
  }

  h3 {
    margin-top: 10px;
    font: 700 1.0625rem / 1.3 var(--hu-font-display);
  }

  .state,
  .features {
    font-size: 0.75rem;
    line-height: 1.3;
  }

  .state,
  .features li {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .state {
    margin: 4px 0 5px;
    color: var(--hu-text-2);
    font-weight: 500;
  }

  .state::before {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--hu-info);
    content: '';
  }

  .state.fix::before {
    background: var(--hu-accent);
  }

  .state.off::before {
    border: 1.5px solid var(--hu-text-3);
    background: none;
  }

  .features li {
    min-height: 19px;
  }

  .features li::before {
    flex: none;
    width: 5px;
    height: 5px;
    margin: 0 3px 0 1px;
    background: var(--hu-accent);
    content: '';
  }

  .features .soon {
    color: var(--hu-text-2);
  }

  .features .soon::before {
    background: var(--hu-text-3);
  }

  a {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    margin-top: auto;
    padding-top: 10px;
    color: var(--hu-accent-text);
    font: 700 0.8125rem / 1.2 var(--hu-font-display);
    text-decoration: none;
  }

  /* The whole card opens the module. */
  a::after {
    position: absolute;
    inset: 0;
    border-radius: 14px;
    content: '';
  }

  a:focus-visible {
    outline: none;
  }

  a:focus-visible::after {
    outline: 2px solid var(--hu-focus);
    outline-offset: 2px;
  }
</style>
