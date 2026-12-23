<script lang="ts">
  import { Button } from '@huter/design-system';

  import type { Judged } from '../../lib/bindings/fixes/Judged';
  import { fixes, trouble } from '../../lib/fixes/api';
  import { href } from '../../lib/route.svelte';
  import Field from '../drive/Field.svelte';

  let password = $state('');
  let judged = $state.raw<Judged | null>(null);
  let leaks = $state<number | null>(null);
  let error = $state<string | null>(null);
  let busy = $state(false);

  const names = ['Guessed at once', 'Weak', 'So-so', 'Good', 'Very good'];

  $effect(() => {
    const asked = password;
    leaks = null;
    error = null;
    if (!asked) {
      judged = null;
      return;
    }
    void fixes()
      .then((api) => api.judge(asked))
      .then((result) => {
        if (asked === password) judged = result;
      });
  });

  async function check() {
    const asked = password;
    busy = true;
    error = null;
    try {
      const found = await (await fixes()).leaks(asked);
      if (asked === password) leaks = found;
    } catch (reason) {
      error = trouble(reason).means;
    } finally {
      busy = false;
    }
  }
</script>

<div class="page">
  <section aria-labelledby="check-title">
    <h2 id="check-title">Is a password good, and has it leaked?</h2>
    <Field
      label="Password"
      secret
      autocomplete="off"
      bind:value={password}
      hint="It stays on this PC. Only five characters of a scrambled copy are sent to look for leaks."
    />
    {#if judged}
      <div class="strength" role="status">
        <meter min="0" max="4" value={judged.score} aria-label="Password strength"></meter>
        <span>{names[judged.score]}. {judged.tip ?? ''}</span>
      </div>
    {/if}
    <div><Button kind="primary" onclick={check} disabled={busy || !password}>Check for leaks</Button></div>
    <p role="status">
      {#if leaks === 0}
        Not found in known leaks. That is no promise it is safe, so keep it for one account only.
      {:else if leaks !== null}
        Found {leaks.toLocaleString('en')} times in leaks. Don't use it anywhere, and change it where you do.
      {/if}
    </p>
    {#if error}<p role="alert">{error}</p>{/if}
  </section>

  <section aria-labelledby="two-title">
    <h2 id="two-title">A second step for your accounts</h2>
    <p>With two-step sign-in, a leaked password alone is not enough to get into your account.</p>
    <ul>
      <li><a href={href('help', 'two-factor')}>Turn on two-step sign-in</a></li>
      <li><a href={href('help', 'password-manager')}>Start a password manager</a></li>
      <li><a href={href('help', 'accounts')}>Account security checklist</a></li>
    </ul>
  </section>
</div>

<style>
  .page {
    display: grid;
    gap: var(--hu-space-4);
    max-width: 760px;
  }

  section {
    display: grid;
    gap: var(--hu-space-3);
    padding: var(--hu-space-5);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  h2 {
    font: 700 1.125rem / 1.35 var(--hu-font-display);
  }

  p {
    color: var(--hu-text-2);
  }

  ul {
    display: grid;
    gap: var(--hu-space-2);
  }

  a {
    color: var(--hu-accent-text);
  }

  .strength {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-2) var(--hu-space-4);
    font-size: var(--hu-size-14);
  }

  meter {
    width: 140px;
    height: 10px;
  }
</style>
