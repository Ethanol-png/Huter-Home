<!-- Which apps Windows lets use what. Nothing is switched here. -->
<script lang="ts">
  import { Button, Pill } from '@huter/design-system';

  import { pc } from '../../lib/pc/api';
  import { reveal } from '../../lib/reveal';
  import { href } from '../../lib/route.svelte';
  import { privacyApi, why, type AppUse, type Permission, type Switch } from './api';

  const TITLES: Record<string, string> = {
    camera: 'Camera',
    microphone: 'Microphone',
    location: 'Location',
    'screen-capture': 'Screen capture',
    contacts: 'Contacts',
    calendar: 'Calendar',
    email: 'Email',
    messages: 'Messages',
    'call-history': 'Call history',
    account: 'Account details',
    notifications: 'Notifications',
    documents: 'Documents folder',
    pictures: 'Pictures folder',
    videos: 'Videos folder',
    downloads: 'Downloads folder',
    'all-files': 'All your files',
  };

  const SWITCHES: Record<Switch, string> = {
    on: 'On',
    off: 'Off',
    'off-by-policy': 'Off, set by a policy',
    'off-for-pc': 'Off for everybody on this PC',
    'not-set': 'Windows records nothing',
    unknown: "Couldn't check",
  };

  let permissions = $state.raw<Permission[]>();
  let error = $state<string>();
  /** A settings page that didn't open, said in its own section. */
  let failed = $state.raw<{ id: string; text: string }>();

  async function load() {
    error = undefined;
    try {
      permissions = await (await privacyApi()).permissions();
    } catch (thrown) {
      error = why(thrown);
    }
  }
  void load();

  async function open(id: string) {
    failed = undefined;
    try {
      await (await pc()).openSettings(`permission.${id}`);
    } catch (thrown) {
      failed = { id, text: String(thrown) };
    }
  }

  function used(app: AppUse): string {
    if (!app.last_used) return 'no use recorded';
    return `last used ${new Date(app.last_used).toLocaleDateString('en', { dateStyle: 'medium' })}`;
  }

  const allowed = (app: AppUse) =>
    app.allowed === 'yes' ? 'Allowed' : app.allowed === 'asks' ? 'Asks first' : 'Not allowed';
</script>

<div class="page">
  <p>
    What Windows lets apps use. Desktop programs share one switch and are listed once they've used it. Programs can reach some
    of these, such as the screen, without appearing here.
    <a href={href('scan', 'activity')}>See recent camera and microphone use</a>.
  </p>
  <div><Button onclick={load}>Look again</Button></div>
  {#if error}<p role="alert">{error}</p>{/if}
  {#if !permissions && !error}<p role="status">Looking…</p>{/if}
  {#each permissions ?? [] as permission (permission.id)}
    {const title = $derived(TITLES[permission.id] ?? permission.id)}
    <section aria-label={title}>
      <header>
        <h2>{title}</h2>
        <Pill>{SWITCHES[permission.switch]}</Pill>
        <Button kind="quiet" onclick={() => open(permission.id)}>Open {title.toLowerCase()} settings</Button>
      </header>
      {#if failed?.id === permission.id}<p role="alert" {@attach reveal}>{failed.text}</p>{/if}
      {#if permission.apps.length > 0}
        <ul>
          {#each permission.apps as app (app.id)}
            <li>
              <strong title={app.id}>{app.name}</strong>
              <span>{allowed(app)}{app.desktop ? ', desktop program' : ''}, {used(app)}</span>
            </li>
          {/each}
        </ul>
      {:else if permission.switch !== 'unknown'}
        <p>No apps are listed.</p>
      {/if}
    </section>
  {/each}
</div>

<style>
  .page {
    display: grid;
    gap: var(--hu-space-4);
  }

  p,
  span {
    color: var(--hu-text-2);
  }

  a {
    color: var(--hu-accent-text);
    font-weight: 600;
  }

  section {
    display: grid;
    gap: var(--hu-space-3);
    padding: var(--hu-space-4) var(--hu-space-5);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-3);
  }

  h2 {
    margin-right: auto;
    font: 700 1.0625rem / 1.35 var(--hu-font-display);
  }

  li {
    display: flex;
    flex-wrap: wrap;
    gap: 2px var(--hu-space-4);
    overflow-wrap: anywhere;
  }

  strong {
    flex: 0 1 280px;
    font-weight: 600;
  }
</style>
