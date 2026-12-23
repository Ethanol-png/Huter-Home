<script lang="ts">
  import { Button, Pill } from '@huter/design-system';

  import type { DeepItemView } from '../../lib/bindings/deep/DeepItemView';
  import { pc } from '../../lib/pc/api';
  import { browserNames, files, size, splitPath, why } from '../../lib/pc/words';
  import { reveal } from '../../lib/reveal';
  import { DOWNLOADS } from './deep-words';
  import { deep } from './deep.svelte';
  import Tick from './Tick.svelte';

  interface Props {
    item: DeepItemView;
  }

  let { item }: Props = $props();

  const needsYou = $derived(item.fix.group === 'needs-you');
  // A restore point or a drive optimisation takes nothing away that could be missed.
  const lasting = $derived(item.fix.undo === 'none' && !needsYou && !['restore-point', 'drives'].includes(item.step));
  const listed = $derived(item.step === 'junk' || item.step === 'browser-data');
  const ticks = $derived(deep.stateOf(item));
  const lines = $derived(deep.lines.get(item.key) ?? []);
  const title = $derived.by(() => {
    if (!item.browser) return item.words.title;
    const name = browserNames[item.browser.browser];
    const profile = ['Default', 'all'].includes(item.browser.name) ? '' : `, ${item.browser.name}`;
    return `${item.words.title}, ${name}${profile}`;
  });

  let error = $state<string | null>(null);

  async function open() {
    error = null;
    try {
      await (await pc()).openSettings(item.settings ?? '');
    } catch (reason) {
      error = String(reason);
    }
  }
</script>

<li>
  {#if !needsYou}
    <Tick
      checked={ticks === 'all'}
      partly={ticks === 'some'}
      disabled={item.blocked !== null}
      label={title}
      onchange={(checked) => deep.tickItem(item, checked)}
    />
  {/if}
  <div class="about">
    <h3>
      {title}
      {#if lasting}<Pill>Can't be undone</Pill>{/if}
      {#if item.fix.needs.restart}<Pill>Needs a restart</Pill>{/if}
    </h3>
    <p>{item.words.means}</p>
    {#if item.blocked}<p>{why(item.blocked)}</p>{/if}
    {#if (needsYou || item.step === 'fixes') && item.words.will_do}<p>{item.words.will_do}</p>{/if}
    {#if needsYou && item.words.button}<Button onclick={open}>{item.words.button}</Button>{/if}
    {#if error}<p role="alert">{error}</p>{/if}
    {#if listed && item.blocked === null}
      <details
        ontoggle={(event) => {
          if (event.currentTarget.open && lines.length === 0) void deep.more(item);
        }}
      >
        <summary>See {files(item.count)}</summary>
        <ul>
          {#each lines as line (line.id)}
            <li>
              <Tick
                checked={deep.isTicked(item, line)}
                label={line.paths.map((path) => splitPath(path).name).join(', ')}
                onchange={() => deep.tickLine(item, line)}
              />
              <span class="path">{line.paths.join(', ')}</span>
              <span class="size">{size(line.bytes)}</span>
            </li>
          {/each}
        </ul>
        {#if lines.length < item.count}
          <Button kind="quiet" onclick={() => deep.more(item)}>Show more</Button>
        {/if}
      </details>
    {/if}
    {#if deep.error && deep.at === item.key}<p class="problem" role="alert" {@attach reveal}>{deep.error}</p>{/if}
  </div>
  {#if item.bytes > 0}
    <span class="size">{DOWNLOADS.includes(item.step) ? `up to ${size(item.bytes)}` : size(item.bytes)}</span>
  {/if}
</li>

<style>
  li {
    display: flex;
    gap: var(--hu-space-4);
    padding: var(--hu-space-4) var(--hu-space-5);
  }

  li {
    border-top: 1px solid var(--hu-border);
  }

  li:first-child {
    border-top: 0;
  }

  .about {
    display: grid;
    justify-items: start;
    gap: var(--hu-space-1);
    flex: 1;
    min-width: 0;
  }

  h3 {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-2);
    font: 600 1rem / 1.5 var(--hu-font-body);
    overflow-wrap: anywhere;
  }

  p {
    max-width: 68ch;
    color: var(--hu-text-2);
    font-size: var(--hu-size-14);
  }

  /* Scrolled into view, it must not end up behind the bar at the bottom. */
  .problem {
    scroll-margin-bottom: 120px;
  }

  .size {
    flex: none;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  details {
    justify-self: stretch;
    margin-top: var(--hu-space-2);
    font-size: var(--hu-size-14);
  }

  summary {
    cursor: pointer;
  }

  ul {
    max-height: 320px;
    margin: var(--hu-space-2) 0;
    overflow-y: auto;
  }

  ul li {
    gap: var(--hu-space-3);
    padding: 6px 8px 6px 2px;
    border-top: 0;
  }

  .path {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
</style>
