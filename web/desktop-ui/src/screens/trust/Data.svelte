<!-- What Hüter keeps about the person: take a copy, or forget what is ticked. -->
<script lang="ts">
  import { Button } from '@huter/design-system';

  import type { Outcome } from '../../lib/bindings/trust/Outcome';
  import type { OwnData } from '../../lib/bindings/trust/OwnData';
  import { size } from '../../lib/pc/words';
  import { href } from '../../lib/route.svelte';
  import Confirm from '../../modules/clean/Confirm.svelte';
  import Tick from '../../modules/clean/Tick.svelte';
  import { trustApi } from './api';

  const GROUPS = [
    {
      id: 'timeline',
      title: 'The activity timeline',
      holds: 'What Hüter noticed, what it compares with, and what you said not to be told about.',
      warning: 'Watching starts afresh: what is on this PC now counts as normal.',
    },
    {
      id: 'network',
      title: 'The home network',
      holds: 'Devices and the names you gave them, apps that used the network, outages, internet speed results, your plan and your yes to M-Lab.',
      warning: 'Devices at home will look new again.',
    },
    { id: 'pc-history', title: 'Scores, drive health and PC speed tests', holds: 'How the drives and the PC did on earlier days.' },
    { id: 'guides', title: 'Ticks in the guides', holds: 'Which steps you ticked.' },
    {
      id: 'deep-clean',
      title: 'Deep Clean',
      holds: 'Your saved choices, the last report and how long steps took.',
      warning: '“Undo all” for the last Deep Clean goes with its report. The Undo history keeps each change.',
    },
    {
      id: 'scan',
      title: 'Scans',
      holds: 'The last scan and the files you said are fine.',
      warning: 'Files you said are fine can be reported again.',
    },
    {
      id: 'backups',
      title: 'Which folders to back up',
      holds: 'The list of folders, the place last used and the date of the last backup.',
      warning: 'Hüter loses the list of folders and the date of the last backup, not the backups.',
    },
  ];
  const titleOf = (id: string) => GROUPS.find((group) => group.id === id)?.title ?? id;

  let found = $state<OwnData[]>();
  /** Nothing is ticked until the person ticks it. */
  let ticked = $state<string[]>([]);
  let busy = $state(false);
  let said = $state<string>();
  let errors = $state<string[]>([]);

  const load = async () => {
    found = await (await trustApi()).data();
  };

  async function run(action: () => Promise<void>) {
    busy = true;
    said = undefined;
    errors = [];
    try {
      await action();
    } catch (thrown) {
      errors = [String(thrown)];
    }
    busy = false;
  }

  const failures = (outcomes: Outcome[]) =>
    outcomes.flatMap(({ id, error }) => (error ? [`${titleOf(id)}: ${error}`] : []));

  const exportAll = () =>
    run(async () => {
      const copy = await (await trustApi()).exportData(GROUPS.map((group) => group.id));
      if (!copy) return;
      errors = failures(copy.outcomes);
      said = `The copy is in ${copy.folder}.`;
    });

  const forget = () =>
    run(async () => {
      const outcomes = await (await trustApi()).forgetData(ticked);
      errors = failures(outcomes);
      if (errors.length === 0) said = 'Forgotten.';
      ticked = [];
      await load();
    });

  const warning = $derived(
    [
      'This can’t be undone.',
      ...GROUPS.filter((group) => ticked.includes(group.id)).flatMap((group) => group.warning ?? []),
    ].join(' '),
  );

  function holding(id: string): string {
    const item = found?.find((data) => data.id === id);
    if (!item || item.files === null || item.bytes === null) return 'Hüter can’t tell what is here.';
    if (item.files === 0) return 'Nothing kept.';
    return `${item.files} ${item.files === 1 ? 'file' : 'files'}, ${size(item.bytes)}`;
  }

  void run(load);
</script>

<section aria-labelledby="yours">
  <h2 id="yours">Your data</h2>
  <p>What Hüter keeps about you, in its own folder on this PC. Tick what it should forget.</p>
  {#if found}
    <ul>
      {#each GROUPS as { id, title, holds } (id)}
        <li class={{ apart: id === 'backups' }}>
          <Tick
            label={title}
            checked={ticked.includes(id)}
            disabled={busy}
            onchange={(on) => (ticked = on ? [...ticked, id] : ticked.filter((other) => other !== id))}
          />
          <div>
            <strong>{title}</strong>
            <p>{holds} {holding(id)}</p>
          </div>
        </li>
      {/each}
    </ul>
    <p>While Hüter is open it goes on noting what it sees, so new records appear.</p>
    <div>
      <Confirm
        action="Forget what is ticked"
        {warning}
        confirm="Forget it"
        keep="Keep it"
        disabled={busy || ticked.length === 0}
        onconfirm={forget}
      />
    </div>
    <h3>Take a copy</h3>
    <p>
      The copy goes into a new folder in the place you pick. It is <strong>not redacted</strong>: it can hold names
      of devices and networks, addresses and the paths of your files. Keep it to yourself.
    </p>
    <div><Button onclick={exportAll} disabled={busy}>Save a copy of all of it</Button></div>
  {/if}
  <p role="status">{said ?? ''}</p>
  {#if errors.length > 0}
    <div role="alert">
      {#each errors as error (error)}<p>{error}</p>{/each}
    </div>
  {/if}
</section>

<section aria-labelledby="stays">
  <h2 id="stays">Always kept</h2>
  <p>None of this is forgotten or copied here, because you may need it to get something back or to stay safe.</p>
  <ul class="plain">
    <li>Quarantine, and files that are held for a few days after a clean-up.</li>
    <li>The undo history, including the service’s own.</li>
    <li>Encrypted drives and backups.</li>
    <li>That you switched watching off, so that it stays off.</li>
    <li>
      What Hüter keeps about your router. The router’s login has its own button under
      <a href={href('router', 'updates')}>Router, then Updates</a>.
    </li>
  </ul>
</section>

<style>
  section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--hu-space-3);
    margin-bottom: var(--hu-space-6);
    overflow-wrap: anywhere;
  }

  h2 {
    font: 700 1.25rem / 1.35 var(--hu-font-display);
  }

  h3 {
    margin-top: var(--hu-space-4);
    font: 700 1rem / 1.35 var(--hu-font-display);
  }

  ul {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--hu-space-3);
  }

  ul:not(.plain) li {
    display: flex;
    gap: var(--hu-space-3);
    padding: var(--hu-space-4);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  ul:not(.plain) li.apart {
    margin-top: var(--hu-space-4);
  }

  ul:not(.plain) li div {
    min-width: 0;
  }

  .plain {
    padding-left: var(--hu-space-5);
    list-style: disc;
  }

  p,
  .plain li {
    color: var(--hu-text-2);
  }

  a {
    color: inherit;
    text-underline-offset: 3px;
  }
</style>
