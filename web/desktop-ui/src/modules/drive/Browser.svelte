<!-- The files on the open drive. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import { Button, Icon, Pill } from '@huter/design-system';

  import type { Menus } from '../../lib/encryption/menus';
  import { reveal } from '../../lib/reveal';
  import Card from './Card.svelte';
  import Crumbs from './Crumbs.svelte';
  import LookAfter from './LookAfter.svelte';
  import Note from './Note.svelte';
  import { named, problem, size, type DriveApi, type OpenDrive } from './api';
  import { inFolder } from './files';

  interface Props {
    api: DriveApi;
    menus: Menus;
    drive: OpenDrive;
    onlock: () => void;
    onnewcode: (code: string) => void;
  }

  let { api, menus, drive = $bindable(), onlock, onnewcode }: Props = $props();

  type Said = { status: 'good' | 'attention'; text: string; more?: string[] };

  let folder = $state('');
  let deleteOriginals = $state(false);
  let removing = $state<string>();
  let doing = $state('');
  let said = $state<Said>();
  /** What lies unencrypted beside the drive on its stick. */
  let loose = $state.raw<string[]>([]);
  /** Whether moving it in was asked for and waits for a second click. */
  let moving = $state(false);
  /** A row of the list, and where it was, as removing it takes it away. */
  type Row = { path: string; folder: string; index: number };
  /** What `doing` and `said` belong to: a row, the card about looking after the drive, or else the top. */
  let at = $state.raw<Row | 'care'>();

  const rows = $derived(inFolder(drive.entries, folder));
  const here = $derived.by(() => {
    if (at === undefined || at === 'care') return undefined;
    const { path } = at;
    return rows.some((row) => row.path === path) ? path : undefined;
  });
  /** Where to say it if the row left the folder that is showing. */
  const gone = $derived(
    at !== undefined && at !== 'care' && here === undefined && at.folder === folder ? Math.min(at.index, rows.length) : -1,
  );
  const cipher = $derived(menus.ciphers.find((c) => c.id === drive.info.cipher)?.label);
  const type = $derived(menus.types.find((t) => t.id === drive.info.method)?.label);

  async function lookBeside() {
    try {
      loose = await api.loose();
    } catch {
      // The next click says what is wrong.
    }
  }

  onMount(() => void lookBeside());

  /** Runs one thing at a time, then shows what the drive holds now. */
  async function run(what: string, job: () => Promise<Said | undefined>, about?: Row | 'care') {
    if (doing) return;
    at = about;
    doing = what;
    said = undefined;
    try {
      said = await job();
      const now = await api.current();
      if (now) drive = now;
      await lookBeside();
    } catch (thrown) {
      const { code, text } = problem(thrown);
      if (code === 'locked') onlock();
      said = { status: 'attention', text };
    }
    doing = '';
  }

  const files = (n: number) => (n === 1 ? '1 file' : `${n} files`);

  const rowOf = (path: string): Row => ({ path, folder, index: rows.findIndex((row) => row.path === path) });

  const add = (wholeFolder: boolean) =>
    run('Encrypting…', async () => {
      const report = await api.add(wholeFolder, deleteOriginals, (bytes) => {
        doing = `Encrypting… ${size(bytes)} done`;
      });
      if (!report) return undefined;
      const kept = deleteOriginals ? ` ${files(report.originals_deleted)} deleted from this PC.` : '';
      return {
        status: report.skipped.length ? 'attention' : 'good',
        text: `${files(report.added)} encrypted onto the drive.${kept}`,
        more: report.skipped.map(([path, why]) => `Left out: ${path} (${why})`),
      };
    });

  const moveIn = () =>
    run('Moving them in…', async () => {
      moving = false;
      const report = await api.moveIn((bytes) => {
        doing = `Moving them in… ${size(bytes)} done`;
      });
      return {
        status: report.skipped.length ? 'attention' : 'good',
        text: `${files(report.originals_deleted)} moved into the encrypted drive.`,
        more: report.skipped.map(([path, why]) => `Still on the stick: ${path} (${why})`),
      };
    });

  const copyOut = (path: string) =>
    run(
      'Copying out…',
      async () => {
        const count = await api.copyOut(path);
        if (count === null) return undefined;
        return { status: 'good', text: `${files(count)} copied out. The copy on this PC isn't encrypted.` };
      },
      rowOf(path),
    );

  const remove = (path: string) =>
    run(
      'Removing…',
      async () => {
        removing = undefined;
        await api.remove(path);
        return { status: 'good', text: `${path} is removed from the drive.` };
      },
      rowOf(path),
    );

  const check = () =>
    run(
      'Reading every file…',
      async () => {
        const { intact, damaged, missing } = await api.check();
        const bad = [...damaged.map((p) => `Damaged: ${p}`), ...missing.map((p) => `Missing: ${p}`)];
        return bad.length
          ? { status: 'attention', text: `${files(bad.length)} can't be read. ${files(intact)} intact.`, more: bad }
          : { status: 'good', text: `${files(intact)} read. Nothing is damaged.` };
      },
      'care',
    );

  async function changePassword(password: string) {
    await run(
      'Changing the password…',
      async () => {
        await api.changePassword(password);
        return {
          status: 'good',
          text: 'The new password works from now on. A copy of the drive made earlier still opens with the old one.',
        };
      },
      'care',
    );
    return said?.status === 'good';
  }

  const newCode = () =>
    run(
      'Making a new recovery code…',
      async () => {
        onnewcode(await api.newRecoveryCode());
        return undefined;
      },
      'care',
    );
</script>

{#snippet became()}
  {#if doing || said}
    <div class="said" {@attach reveal}>
      {#if doing}<Note status="info">{doing}</Note>{/if}
      {#if said}
        <Note status={said.status}>
          {said.text}
          {#each said.more ?? [] as line (line)}<br />{line}{/each}
        </Note>
      {/if}
    </div>
  {/if}
{/snippet}

{#snippet removed()}<li><div class="outcome">{@render became()}</div></li>{/snippet}

<!-- Files may have been copied onto the stick while another window was in front. -->
<svelte:window onfocus={lookBeside} />

<Card title={drive.info.name}>
  {#snippet aside()}
    <Button kind="primary" icon="drive-locked" disabled={doing !== ''} onclick={onlock}>Lock the drive</Button>
  {/snippet}
  <p class="facts">
    <Pill kind="info">Open</Pill>
    {#if drive.read_only}<Pill>Read-only</Pill>{/if}
    <span>{type}, {cipher}. Locks itself after 10 minutes without use, or when you unplug it.</span>
  </p>
  {#if drive.repairs.length}
    <Note status="info">
      The drive wasn't locked before it was unplugged last time. What was damaged has been put right from its spare copy.
    </Note>
  {/if}

  {#if loose.length && !drive.read_only}
    <Note status="attention">
      Not everything on this stick is encrypted: {named(loose)}. Anyone who has the stick can read it.
      {#if moving}
        <br />Each file is encrypted into the drive, read back, and only then removed from the stick. Special software can
        sometimes bring deleted files back from a USB stick, so treat what was on it as possibly seen.
      {/if}
    </Note>
    <div class="buttons">
      {#if moving}
        <Button kind="primary" disabled={doing !== ''} onclick={moveIn}>Move into the drive</Button>
        <Button onclick={() => (moving = false)}>Not now</Button>
      {:else}
        <Button disabled={doing !== ''} onclick={() => (moving = true)}>Move into the drive…</Button>
      {/if}
    </div>
  {/if}

  <div class="buttons">
    <Button icon="lock" disabled={drive.read_only || doing !== ''} onclick={() => add(false)}>Add files</Button>
    <Button disabled={drive.read_only || doing !== ''} onclick={() => add(true)}>Add a folder</Button>
    <label>
      <input type="checkbox" bind:checked={deleteOriginals} disabled={drive.read_only} />
      Delete the originals once their encrypted copy has been checked
    </label>
  </div>
  {#if deleteOriginals}
    <p class="hint">Special software can sometimes bring deleted files back, most of all from a USB stick or SSD.</p>
  {/if}

  {#if at !== 'care' && here === undefined && gone < 0}{@render became()}{/if}

  <Crumbs {folder} top="All files" onpick={(to) => (folder = to)} />

  {#if rows.length || gone >= 0}
    <ul>
      {#each rows as row, index (row.path)}
        {#if gone === index}{@render removed()}{/if}
        <li>
          <span class="name">
            <Icon name={row.folder ? 'folder' : 'file'} size={18} />
            {#if row.folder}
              <button type="button" onclick={() => (folder = row.path)}>{row.name}</button>
            {:else}
              <span>{row.name}</span>
            {/if}
          </span>
          <span class="size">{row.folder ? files(row.files) : size(row.size)}</span>
          <span class="actions">
            {#if removing === row.path}
              <Button kind="danger" disabled={doing !== ''} onclick={() => remove(row.path)}>Remove for good</Button>
              <Button onclick={() => (removing = undefined)}>Keep it</Button>
            {:else}
              <Button kind="quiet" disabled={doing !== ''} onclick={() => copyOut(row.path)} aria-label="Copy out {row.name}">
                Copy out
              </Button>
              {#if !drive.read_only}
                <Button
                  kind="quiet"
                  disabled={doing !== ''}
                  onclick={() => (removing = row.path)}
                  aria-label="Remove {row.name}">Remove</Button
                >
              {/if}
            {/if}
          </span>
          {#if here === row.path}<div class="outcome">{@render became()}</div>{/if}
        </li>
      {/each}
      {#if gone === rows.length}{@render removed()}{/if}
    </ul>
  {/if}
  {#if !rows.length}
    <p class="hint">Nothing here yet. Files you add are encrypted before they reach the drive.</p>
  {/if}
</Card>

<LookAfter
  {api}
  title="Look after this drive"
  info={drive.info}
  readOnly={drive.read_only}
  busy={doing !== ''}
  onpassword={changePassword}
  onnewcode={newCode}
>
  {#snippet buttons()}<Button disabled={doing !== ''} onclick={check}>Check every file</Button>{/snippet}
  {#snippet outcome()}{#if at === 'care'}{@render became()}{/if}{/snippet}
  Someone who finds the drive can't read your files or their names, but can see how many there are, roughly how large they
  are and when they changed. A new recovery code replaces the old one.
</LookAfter>

<style>
  .facts,
  .buttons {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-3);
  }

  .facts {
    color: var(--hu-text-2);
  }

  .hint {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }

  label {
    display: flex;
    align-items: center;
    gap: var(--hu-space-2);
    min-height: 24px;
  }

  input {
    flex: none;
    width: 18px;
    height: 18px;
    accent-color: var(--hu-accent);
  }

  ul {
    border-top: 1px solid var(--hu-border);
  }

  ul li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto minmax(170px, auto);
    align-items: center;
    gap: var(--hu-space-2) var(--hu-space-4);
    min-height: 52px;
    border-bottom: 1px solid var(--hu-border);
  }

  .outcome {
    grid-column: 1 / -1;
    padding-bottom: var(--hu-space-3);
  }

  .name {
    display: flex;
    align-items: center;
    gap: var(--hu-space-3);
    overflow-wrap: anywhere;
  }

  .name button {
    min-height: 24px;
    padding: 0;
    border: 0;
    background: none;
    font-weight: 600;
    text-align: left;
    cursor: pointer;
  }

  .name button:hover {
    text-decoration: underline;
  }

  .size {
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: var(--hu-space-4);
  }

  @media (max-width: 760px) {
    ul li {
      grid-template-columns: minmax(0, 1fr);
      padding: var(--hu-space-3) 0;
    }

    .actions {
      justify-content: flex-start;
    }
  }
</style>
