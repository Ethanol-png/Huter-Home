<script lang="ts">
  import { Button } from '@huter/design-system';

  import type { Cloud } from '../../lib/bindings/secrets/Cloud';
  import type { Encryption } from '../../lib/bindings/secrets/Encryption';
  import type { Secret } from '../../lib/bindings/secrets/Secret';
  import type { SecretFile } from '../../lib/bindings/secrets/SecretFile';
  import type { Service } from '../../lib/bindings/secrets/Service';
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
    'tax-paper': {
      title: 'Tax papers',
      means: 'They hold what someone needs to claim money or borrow in your name. Keep them in an encrypted drive.',
    },
  };

  const CLOUDS: Record<Cloud, string> = {
    onedrive: 'Inside your OneDrive folder',
    'onedrive-work': 'Inside your OneDrive work or school folder',
    dropbox: 'Inside your Dropbox folder',
    'dropbox-work': 'Inside your Dropbox work folder',
  };

  const SERVICES: Record<Service, string> = { onedrive: 'OneDrive', dropbox: 'Dropbox' };

  function encrypted(state: Encryption, drive: string | null): string {
    if (state === 'on') {
      return `Windows' drive encryption is on for ${drive}. It protects these files while the PC is switched off, not while you are signed in.`;
    }
    if (state === 'off') {
      return `Windows' drive encryption is off for ${drive}. Whoever gets the PC or its drive could read these files.`;
    }
    return `Hüter couldn't tell whether ${drive ? `drive ${drive}` : 'their drive'} is encrypted.`;
  }

  const byKind = (files: SecretFile[]) =>
    Object.entries(KINDS)
      .map(([secret, words]) => ({ secret, ...words, files: files.filter((file) => file.secret === secret) }))
      .filter((kind) => kind.files.length > 0);

  /** Cloud folders first, then by drive. */
  const places = $derived.by(() => {
    const files = search.found?.files ?? [];
    const found = new Map<string, SecretFile[]>();
    for (const file of files) {
      const key = `${file.cloud ?? '~'}|${file.drive ?? ''}`;
      found.set(key, [...(found.get(key) ?? []), file]);
    }
    return [...found.entries()]
      .sort(([a], [b]) => a.localeCompare(b, 'en'))
      .map(([key, files]) => {
        const [{ cloud, drive, encryption }] = files as [SecretFile, ...SecretFile[]];
        const where = cloud ? CLOUDS[cloud] : 'Not in a cloud folder Hüter knows';
        return {
          key,
          title: `${where}, ${drive ? `on drive ${drive}` : 'drive not known'}`,
          encryption: encrypted(encryption, drive),
          kinds: byKind(files),
        };
      });
  });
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
  {#if found && found.unread.length > 0}
    <p>
      Hüter couldn't read where {found.unread.map((service) => SERVICES[service]).join(' and ')} keeps its files, so
      files there aren't shown as inside it.
    </p>
  {/if}
  {#if places.length > 0}
    <p>Hüter only knows the folders of OneDrive and Dropbox. Another service may copy files too.</p>
  {/if}
  {#each places as place (place.key)}
    <section aria-label={place.title}>
      <h2>{place.title}</h2>
      <p>{place.encryption}</p>
      {#each place.kinds as kind (kind.secret)}
        <h3>{kind.title}</h3>
        <p>{kind.means}</p>
        <ul>
          {#each kind.files as file (file.id)}
            <li>
              <div><FileName path={file.path} /></div>
              <Button onclick={() => search.show(file.id)}>Open its folder</Button>
              {#if search.failed?.id === file.id}<p role="alert" {@attach reveal}>{search.failed.reason}</p>{/if}
            </li>
          {/each}
        </ul>
      {/each}
      <p class="drive"><a href={href('drive')}>Make an encrypted drive</a></p>
    </section>
  {/each}
  <div class="actions">
    <Button onclick={search.find} disabled={job.label !== null}>Look again</Button>
  </div>
{:else}
  <Start
    title="Find files that others shouldn't get"
    text="Looks through your own folders for wallet recovery words, private keys, lists of passwords, scans of identity papers and tax papers, and says where each one is. It only looks, on this PC, and saves nothing."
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

  h3 {
    margin: var(--hu-space-4) 0 var(--hu-space-2);
    font-weight: 700;
  }

  .drive {
    margin: var(--hu-space-3) 0 0;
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
