<script lang="ts">
  import { Mark } from '@huter/design-system';

  import * as router from './ubus';
  import { RouterError, type Backup, type Device, type Info, type Noticed } from './ubus';
  import { level, words } from './words';

  let password = $state('');
  let info = $state.raw<Info | null>(null);
  let spots = $state.raw<Noticed[]>([]);
  let devices = $state.raw<Device[]>([]);
  let backups = $state.raw<Backup[]>([]);
  let error = $state('');
  let busy = $state(false);
  let asking = $state<number | null>(null);

  const problem = (thrown: unknown) => (thrown instanceof RouterError ? thrown.message : 'Something went wrong. Try it again.');

  const nameOf = (device: Device) => device.name ?? device.host ?? device.mac;

  async function load() {
    const [now, found, seen, saved] = await Promise.all([router.info(), router.audit(), router.devices(), router.backups()]);
    info = now;
    const rank = { urgent: 0, attention: 1, info: 2 };
    spots = found.toSorted((a, b) => rank[level(a)] - rank[level(b)]);
    devices = seen.toSorted((a, b) => Number(a.known) - Number(b.known) || nameOf(a).localeCompare(nameOf(b)));
    backups = saved;
  }

  async function run(work: () => Promise<unknown>) {
    busy = true;
    error = '';
    asking = null;
    try {
      await work();
      await load();
    } catch (thrown) {
      error = problem(thrown);
      if (thrown instanceof RouterError && thrown.code === 'password') {
        router.logOut();
        info = null;
      } else if (info) {
        await load().catch(() => {});
      }
    } finally {
      busy = false;
    }
  }

  function signIn(event: SubmitEvent) {
    event.preventDefault();
    void run(async () => {
      await router.logIn(password);
      password = '';
    });
  }

  function signOut() {
    router.logOut();
    info = null;
  }

  const fix = (spot: Noticed) =>
    run(async () => router.apply(router.withFix(await router.currentBundle(), spot.fix!)));

  const when = (seconds: number) =>
    new Date(seconds * 1000).toLocaleString('en', { dateStyle: 'medium', timeStyle: 'short' });
</script>

<main>
  <header>
    <h1><Mark height={28} /> Hüter Router</h1>
    {#if info}<button type="button" class="quiet" onclick={signOut}>Log out</button>{/if}
  </header>

  {#if error}<p class="alert" role="alert">{error}</p>{/if}

  {#if !info}
    <section aria-labelledby="in">
      <h2 id="in">Log in</h2>
      <form onsubmit={signIn}>
        <!-- So that a password manager knows which login this is. -->
        <input type="text" name="username" autocomplete="username" value="root" hidden />
        <label>
          The router's password
          <input type="password" autocomplete="current-password" bind:value={password} />
        </label>
        <button type="submit" disabled={busy || !password}>Log in</button>
      </form>
      <p class="quiet-text">The password goes only to this router.</p>
    </section>
  {:else}
    <p class="quiet-text">
      {info.board.model}, OpenWrt {info.board.version}{info.internet.up ? '' : ', no internet right now'}.
      <a href="../cgi-bin/luci/">All settings</a>
    </p>
    {#if busy}<p role="status">Working. This can take a minute.</p>{/if}

    <section aria-labelledby="spots">
      <h2 id="spots">Weak spots</h2>
      {#each spots as spot (spot.id)}
        {const shown = $derived(words(spot))}
        <article class={level(spot)}>
          <h3>{shown.title}</h3>
          <p>{shown.means}</p>
          {#if shown.willDo}<p class="quiet-text">{shown.willDo}</p>{/if}
          {#if shown.button}<button type="button" disabled={busy} onclick={() => fix(spot)}>{shown.button}</button>{/if}
        </article>
      {:else}
        <p>Nothing to fix.</p>
      {/each}
    </section>

    <section aria-labelledby="devices">
      <h2 id="devices">Devices</h2>
      <ul>
        {#each devices as device (device.mac)}
          <li>
            <div>
              <strong>{nameOf(device)}</strong>
              <span class="quiet-text">
                {device.ip ?? 'Not connected'}{device.online ? '' : ', offline'}{device.known ? '' : ', new'}{device.paused ? ', paused' : ''}
              </span>
            </div>
            <span class="buttons">
              {#if !device.known}
                <button type="button" disabled={busy} aria-label="It's mine: {nameOf(device)}" onclick={() => run(() => router.deviceSet({ mac: device.mac, known: true }))}>
                  It's mine
                </button>
              {/if}
              <button
                type="button"
                disabled={busy}
                aria-label="{device.paused_by_hand ? 'Resume' : 'Pause'} {nameOf(device)}"
                onclick={() => run(() => router.deviceSet({ mac: device.mac, paused: !device.paused_by_hand }))}
              >
                {device.paused_by_hand ? 'Resume' : 'Pause'}
              </button>
            </span>
          </li>
        {/each}
      </ul>
    </section>

    <section aria-labelledby="back">
      <h2 id="back">Go back</h2>
      <ul>
        {#each backups as backup (backup.id)}
          <li>
            <span>Before the change of {when(backup.at)}</span>
            {#if asking === backup.id}
              <span class="buttons">
                <button type="button" disabled={busy} onclick={() => run(() => router.restore(backup.id))}>Go back</button>
                <button type="button" onclick={() => (asking = null)}>Cancel</button>
              </span>
            {:else}
              <button type="button" disabled={busy} onclick={() => (asking = backup.id)}>Go back to this</button>
            {/if}
          </li>
        {:else}
          <li>Nothing has been changed yet.</li>
        {/each}
      </ul>
    </section>
  {/if}
</main>

<style>
  main {
    display: grid;
    gap: var(--hu-space-5);
    max-width: 640px;
    margin: 0 auto;
    padding: var(--hu-space-4);
  }

  header,
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--hu-space-3);
  }

  h1 {
    display: flex;
    align-items: center;
    gap: var(--hu-space-3);
    font: 900 1.5rem / 1.2 var(--hu-font-display);
  }

  h2 {
    margin-bottom: var(--hu-space-3);
    font: 700 1.125rem / 1.35 var(--hu-font-display);
  }

  h3 {
    font: 700 1rem / 1.35 var(--hu-font-display);
  }

  section,
  ul {
    display: grid;
    gap: var(--hu-space-3);
  }

  article,
  li,
  form {
    padding: var(--hu-space-4);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-control);
    background: var(--hu-card);
  }

  article {
    display: grid;
    justify-items: start;
    gap: var(--hu-space-2);
    border-left-width: 4px;
  }

  article.urgent {
    border-left-color: var(--hu-danger);
  }

  article.attention {
    border-left-color: var(--hu-accent);
  }

  form {
    display: grid;
    justify-items: start;
    gap: var(--hu-space-3);
  }

  label {
    display: grid;
    gap: 6px;
    width: 100%;
    font-weight: 600;
  }

  input {
    min-height: 44px;
    padding: 0 var(--hu-space-3);
    border: 1.5px solid var(--hu-border-strong);
    border-radius: var(--hu-radius-control);
    background: var(--hu-panel);
  }

  button {
    min-height: 44px;
    padding: 0 var(--hu-space-4);
    border: 1.5px solid var(--hu-border-strong);
    border-radius: var(--hu-radius-control);
    background: transparent;
    cursor: pointer;
  }

  button:disabled {
    opacity: 0.5;
  }

  button.quiet {
    border: 0;
    color: var(--hu-accent-text);
  }

  li span.quiet-text {
    display: block;
  }

  .quiet-text {
    color: var(--hu-text-2);
    font-size: var(--hu-size-14);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-2);
  }

  .alert {
    padding: var(--hu-space-3) var(--hu-space-4);
    border: 1px solid var(--hu-danger);
    border-radius: var(--hu-radius-control);
  }

  a {
    color: var(--hu-accent-text);
  }
</style>
