<script lang="ts">
  import { Button } from '@huter/design-system';

  import type { Secret } from '../../lib/bindings/secrets/Secret';
  import { files, number } from '../../lib/pc/words';
  import { reveal } from '../../lib/reveal';
  import { href } from '../../lib/route.svelte';
  import { secrets } from '../../lib/secrets/api';
  import FileName from '../clean/FileName.svelte';
  import { job } from '../clean/job.svelte';
  import Start from '../clean/Start.svelte';
  import Working from '../clean/Working.svelte';
  import { secretSearch as search } from './search.svelte';

  const KINDS: Record<Secret, { title: string; means: string }> = {
    'seed-phrase': {
      title: 'Wallet recovery words',
      means: 'Anyone who reads them can take the money in the wallet. Write them on paper, then delete the file.',
    },
    'private-key': {
      title: 'Private keys',
      means: 'A key opens servers, code or mail in your name. It should have a password, or live in an encrypted drive.',
    },
    'password-list': {
      title: 'Lists of passwords',
      means: 'Malware looks for these first. Move the passwords into a password manager, then delete the file.',
    },
    'identity-paper': {
      title: 'Identity papers',
      means: 'A scan of a passport or licence is enough for someone to pretend to be you. Keep it in an encrypted drive.',
    },
  };

  const groups = $derived(
    Object.entries(KINDS)
      .map(([secret, words]) => ({
        secret,
        ...words,
        files: search.found?.files.filter((file) => file.secret === secret) ?? [],
      }))
      .filter((group) => group.files.length > 0),
  );
</script>

{#if search.error}<p role="alert" {@attach reveal}>{search.error}</p>{/if}

{#if search.busy}
  <Working detail={search.lookedAt === null ? null : `${files(search.lookedAt)} looked at`} />
{:else if search.found}
  {const { found } = $derived(search)}
  <p>
    {#if found}
      {number(found.total)} found among {files(found.looked_at)}.
      {#if found.stopped}You stopped before the end, so there may be more.{/if}
      {#if found.unreadable_folders > 0}{number(found.unreadable_folders)} folders couldn't be read.{/if}
      {#if found.total > found.files.length}Only the first {number(found.files.length)} are listed.{/if}
      {#if found.total === 0}That doesn't prove there are none: Hüter reads only small text files.{/if}
    {/if}
  </p>
  {#each groups as group (group.secret)}
    <section aria-label={group.title}>
      <h2>{group.title}</h2>
      <p>{group.means}</p>
      <ul>
        {#each group.files as file (file.id)}
          <li>
            <div><FileName path={file.path} /></div>
            <Button onclick={() => search.show(file.id)}>Open its folder</Button>
            {#if search.failed?.id === file.id}<p role="alert" {@attach reveal}>{search.failed.reason}</p>{/if}
          </li>
        {/each}
      </ul>
    </section>
  {/each}
  <div class="actions">
    <a href={href('drive')}>Make an encrypted drive</a>
    <Button onclick={search.find} disabled={job.label !== null}>Look again</Button>
  </div>
{:else}
  <Start
    title="Find files that others shouldn't get"
    text="Looks through your own folders for wallet recovery words, private keys, lists of passwords and scans of identity papers. It only looks, on this PC, and saves nothing."
    action="Find secret files"
    onstart={search.find}
  />
{/if}

<style>
  p {
    max-width: 68ch;
    margin-bottom: var(--hu-space-3);
    color: var(--hu-text-2);
  }

  section {
    margin-bottom: var(--hu-space-4);
    padding: var(--hu-space-5);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  h2 {
    margin-bottom: var(--hu-space-2);
    font: 700 1.125rem / 1.35 var(--hu-font-display);
  }

  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-3);
    padding: var(--hu-space-3) 0;
    border-top: 1px solid var(--hu-border);
  }

  li div {
    flex: 1 1 240px;
    min-width: 0;
  }

  li p {
    flex-basis: 100%;
    margin: 0;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-4);
  }

  a {
    color: var(--hu-accent-text);
    font-weight: 600;
  }
</style>
