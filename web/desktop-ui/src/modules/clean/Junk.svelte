<script lang="ts">
  import { Button, Pill } from '@huter/design-system';

  import type { JunkGroupView } from '../../lib/bindings/pc/JunkGroupView';
  import { browserNames, cautions, files, size, splitPath, why } from '../../lib/pc/words';
  import { reveal } from '../../lib/reveal';
  import ActionBar from './ActionBar.svelte';
  import Confirm from './Confirm.svelte';
  import Done from './Done.svelte';
  import Start from './Start.svelte';
  import { junk } from './stores.svelte';
  import Tick from './Tick.svelte';
  import Working from './Working.svelte';

  /** This PC first, then one block for each browser and profile. */
  const blocks = $derived.by(() => {
    const byTitle = new Map<string, JunkGroupView[]>();
    for (const group of junk.found?.groups ?? []) {
      const title = titleOf(group);
      byTitle.set(title, [...(byTitle.get(title) ?? []), group]);
    }
    return [...byTitle];
  });

  function titleOf({ browser }: JunkGroupView): string {
    if (!browser) return 'Windows and apps';
    const name = browserNames[browser.browser];
    // Most people have one profile, and its folder name says nothing to them.
    return ['Default', 'all'].includes(browser.name) || browser.name.endsWith('.default-release')
      ? name
      : `${name}, ${browser.name}`;
  }

  const again = () => {
    junk.moved = null;
    void junk.find();
  };
</script>

{#snippet wentWrong()}
  <p class="problem" role="alert" {@attach reveal}>{junk.error}</p>
{/snippet}

{#if junk.error && !junk.found}{@render wentWrong()}{/if}

{#if junk.busy}
  <Working />
{:else if junk.moved}
  <Done moved={junk.moved} onagain={again} />
{:else if junk.found}
  {#each blocks as [title, groups] (title)}
    <section aria-label={title}>
      <h2>{title}</h2>
      {#if groups.some((group) => group.blocked?.why === 'browser-running')}
        <p class="blocked">{title} is open. Close it, then look again.</p>
      {/if}
      <ul class="groups">
        {#each groups as group (group.key)}
          {const ticks = $derived(junk.stateOf(group))}
          {const lines = $derived(junk.lines.get(group.key) ?? [])}
          <li>
            <Tick
              checked={ticks === 'all'}
              partly={ticks === 'some'}
              disabled={group.blocked !== null}
              label="{group.words.title}, {title}"
              onchange={(checked) => junk.tickGroup(group, checked)}
            />
            <div class="about">
              <h3>
                {group.words.title}
                {#if group.caution}<Pill>{cautions[group.caution]}</Pill>{/if}
              </h3>
              <p>{group.words.means}</p>
              {#if group.blocked && group.blocked.why !== 'browser-running'}<p>{why(group.blocked)}</p>{/if}
              {#if group.unreadable_folders > 0}
                <p>Hüter couldn't look into {group.unreadable_folders} of the folders, so there may be more.</p>
              {/if}
              {#if group.blocked === null}
                <details
                  ontoggle={(event) => {
                    if (event.currentTarget.open && lines.length === 0) void junk.more(group);
                  }}
                >
                  <summary>See {files(group.items)}</summary>
                  <p class="folder">{group.folder}</p>
                  <ul class="lines">
                    {#each lines as line (line.id)}
                      {const names = $derived(line.paths.map((path) => splitPath(path).name).join(', '))}
                      <li>
                        <Tick checked={junk.isTicked(group, line)} label={names} onchange={() => junk.tickLine(group, line)} />
                        <span class="path">{line.paths.map((path) => path.slice(group.folder.length + 1)).join(', ')}</span>
                        <span class="size">{size(line.bytes)}</span>
                      </li>
                    {/each}
                  </ul>
                  {#if lines.length < group.items}
                    <Button kind="quiet" onclick={() => junk.more(group)}>Show more</Button>
                  {/if}
                </details>
              {/if}
              {#if junk.error && junk.at === group.key}{@render wentWrong()}{/if}
            </div>
            <span class="size">{size(group.bytes)}</span>
          </li>
        {/each}
      </ul>
    </section>
  {:else}
    <p>No junk worth cleaning was found.</p>
  {/each}

  {#if junk.found.recycle_bin && junk.found.recycle_bin.items > 0}
    {const bin = $derived(junk.found.recycle_bin)}
    <section class="bin" aria-label="Recycle bin">
      <h2>Recycle bin</h2>
      <p>{files(bin.items)}, {size(bin.bytes)}. Windows empties it for good, so this can't be undone here.</p>
      <Confirm
        action="Empty the recycle bin"
        warning="This deletes everything in the recycle bins of all drives for good."
        confirm="Empty it for good"
        onconfirm={junk.emptyRecycleBin}
      />
      {#if junk.error && junk.at === 'bin'}{@render wentWrong()}{/if}
    </section>
  {/if}
  <p class="note">
    Hüter doesn't clean the registry: it frees nothing and can break Windows. Files that need administrator rights, such
    as old update logs, come later.
  </p>
  <ActionBar
    count={junk.chosen.files}
    bytes={junk.chosen.bytes}
    error={junk.at ? null : junk.error}
    onmove={junk.clean}
    onagain={again}
  />
{:else}
  <Start
    title="See what can go"
    text="Hüter looks through a fixed list of places where Windows, apps and browsers leave junk. You then see every file and decide. Saved passwords and bookmarks are never on the list."
    action="Look for junk"
    onstart={junk.find}
  />
{/if}

<style>
  section {
    margin-bottom: var(--hu-space-5);
  }

  h2 {
    margin-bottom: var(--hu-space-3);
    font: 700 1.125rem / 1.35 var(--hu-font-display);
  }

  .groups {
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  .groups > li {
    display: flex;
    gap: var(--hu-space-4);
    padding: var(--hu-space-4) var(--hu-space-5);
  }

  .groups > li + li {
    border-top: 1px solid var(--hu-border);
  }

  .about {
    flex: 1;
    min-width: 0;
  }

  h3 {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-2);
    font: 600 1rem / 1.5 var(--hu-font-body);
  }

  p {
    max-width: 68ch;
    color: var(--hu-text-2);
    font-size: var(--hu-size-14);
  }

  .blocked {
    margin-bottom: var(--hu-space-3);
    color: var(--hu-text);
  }

  .size {
    flex: none;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  details {
    margin-top: var(--hu-space-2);
    font-size: var(--hu-size-14);
  }

  summary {
    cursor: pointer;
  }

  .folder {
    margin-top: var(--hu-space-2);
    color: var(--hu-text-3);
    overflow-wrap: anywhere;
  }

  .lines {
    max-height: 320px;
    margin: var(--hu-space-2) 0;
    overflow-y: auto;
  }

  .lines li {
    display: flex;
    gap: var(--hu-space-3);
    padding: 6px 8px 6px 2px;
  }

  .path {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .bin {
    display: grid;
    justify-items: start;
    gap: var(--hu-space-3);
    padding: var(--hu-space-5);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  .bin h2 {
    margin: 0;
  }

  .note {
    color: var(--hu-text-3);
  }

  .about .problem,
  .bin .problem {
    margin: var(--hu-space-2) 0 0;
    /* Scrolled into view, it must not end up behind the bar at the bottom. */
    scroll-margin-bottom: 120px;
  }

  .problem {
    margin-bottom: var(--hu-space-4);
    color: var(--hu-text);
  }
</style>
