<script lang="ts">
  import { Button } from '@huter/design-system';
  import { onMount } from 'svelte';

  import type { Trouble } from '../lib/bindings/fixes/Trouble';
  import type { Change } from '../lib/bindings/pc/Change';
  import type { History } from '../lib/bindings/pc/History';
  import { trouble } from '../lib/fixes/api';
  import { dashboard } from '../lib/dashboard.svelte';
  import { pc } from '../lib/pc/api';
  import { day, files, moment, size, splitPath, why } from '../lib/pc/words';
  import Confirm from '../modules/clean/Confirm.svelte';
  import ScreenHeader from '../shell/ScreenHeader.svelte';

  let changes = $state.raw<Change[] | null>(null);
  let missing = $state.raw<Trouble | null>(null);
  /** A change that was changed again since. It can be undone all the same. */
  let changed = $state<string | null>(null);
  let message = $state<string | null>(null);
  let error = $state<string | null>(null);
  /** What went wrong with one change, shown beside its buttons. */
  let failed = $state.raw<{ id: string; reason: string } | null>(null);
  let busy = $state(false);
  /** Files that couldn't go back because a newer one has their name. */
  let taken = $state.raw<string[]>([]);
  let names = $state<Record<string, string[]>>({});

  /** `id` is the change whose button was pressed, if it was one of them. */
  async function act(work: () => Promise<void>, id?: string) {
    busy = true;
    error = null;
    failed = null;
    message = null;
    try {
      await work();
    } catch (reason) {
      if (id) failed = { id, reason: String(reason) };
      else error = String(reason);
    } finally {
      busy = false;
    }
  }

  const show_history = (history: History) => {
    changes = history.changes;
    missing = history.missing;
  };

  const load = async () => show_history(await (await pc()).changes());

  onMount(() => act(load));

  const undo = (change: Change, anyway = false) =>
    act(async () => {
      changed = null;
      try {
        show_history(await (await pc()).changeUndo(change.id, anyway));
      } catch (reason) {
        const problem = trouble(reason);
        if (problem.id === 'fix.problem.changed-since') changed = change.id;
        throw `${problem.title}. ${problem.means}`;
      }
      message = 'The setting is back to what it was.';
      void dashboard.refresh();
    }, change.id);

  const restore = (batch: string, keepBoth = false) =>
    act(async () => {
      const back = await (await pc()).heldRestore(batch, keepBoth);
      message = `${files(back.files)} put back.`;
      if (back.left_alone > 0) {
        const first = back.examples[0];
        message += ` ${files(back.left_alone)} stayed here.`;
        if (first) message += ` ${splitPath(first.path).name}: ${why(first.reason)}`;
      }
      taken = back.examples.some(({ reason }) => reason.why === 'name-taken')
        ? [...taken, batch]
        : taken.filter((other) => other !== batch);
      await load();
    }, batch);

  const remove = (batch: string) =>
    act(async () => {
      message = `${size(await (await pc()).heldDelete(batch))} of space is free now.`;
      await load();
    }, batch);

  const show = (batch: string) =>
    act(async () => {
      names[batch] ??= await (await pc()).heldFiles(batch);
    }, batch);
</script>

<ScreenHeader title="Undo history" intro="Every change Hüter makes is listed here, with a way back." />

<div class="page">
  {#if error}<p role="alert">{error}</p>{/if}
  {#if missing}<p role="alert">Some changes can't be listed. {missing.title}. {missing.means}</p>{/if}
  <p role="status" class={{ empty: !message }}>{message ?? ''}</p>

  {#each changes ?? [] as change (change.id)}
    <article>
      <h2>{change.words.title}</h2>
      <p>{change.words.means}</p>
      <p class="when">
        {moment(change.at)}{#if change.held}. {size(change.held.bytes)}, kept until {day(change.held.until)}{/if}
      </p>
      {#if change.held}
        {const { batch, files: held } = $derived(change.held)}
        <details ontoggle={(event) => event.currentTarget.open && show(batch)}>
          <summary>See the files</summary>
          <ul>
            {#each names[batch] ?? [] as path (path)}<li>{path}</li>{/each}
            {#if names[batch] && held > names[batch].length}<li>And {files(held - names[batch].length)} more.</li>{/if}
          </ul>
        </details>
        <div class="actions">
          <Button icon="undo" onclick={() => restore(batch)} disabled={busy}>Put them back</Button>
          {#if taken.includes(batch)}
            <Button onclick={() => restore(batch, true)} disabled={busy}>Put them next to the newer files</Button>
          {/if}
          <Confirm
            action="Free the space now"
            warning="This deletes {files(held)} for good. It can't be undone."
            confirm="Delete for good"
            onconfirm={() => remove(batch)}
            disabled={busy}
          />
        </div>
      {:else if change.can_undo}
        <div class="actions">
          <Button icon="undo" onclick={() => undo(change)} disabled={busy}>Undo</Button>
          {#if changed === change.id}
            <Button onclick={() => undo(change, true)} disabled={busy}>Undo anyway</Button>
          {/if}
        </div>
      {:else}
        <p class="when">{change.undone ? 'Undone.' : "This can't be undone."}</p>
      {/if}
      {#if failed?.id === change.id}<p role="alert">{failed.reason}</p>{/if}
    </article>
  {:else}
    {#if changes}<p>Hüter hasn't changed anything on this PC.</p>{/if}
  {/each}
</div>

<style>
  .page {
    display: grid;
    gap: var(--hu-space-4);
    max-width: 760px;
  }

  .empty {
    display: none;
  }

  article {
    display: grid;
    justify-items: start;
    gap: var(--hu-space-2);
    padding: var(--hu-space-5);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  h2 {
    font: 700 1.125rem / 1.35 var(--hu-font-display);
    overflow-wrap: anywhere;
  }

  article p {
    color: var(--hu-text-2);
  }

  article .when {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }

  details {
    font-size: var(--hu-size-14);
  }

  summary {
    cursor: pointer;
  }

  details ul {
    max-height: 260px;
    margin-top: var(--hu-space-2);
    overflow-y: auto;
    color: var(--hu-text-2);
  }

  li {
    overflow-wrap: anywhere;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-3);
    margin-top: var(--hu-space-2);
  }
</style>
