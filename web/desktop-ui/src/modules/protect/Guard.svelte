<script lang="ts">
  import { Button, Pill } from '@huter/design-system';

  import { pc } from '../../lib/pc/api';

  let error = $state<string | null>(null);

  async function open() {
    error = null;
    try {
      await (await pc()).openGuard();
    } catch (reason) {
      error = String(reason);
    }
  }
</script>

<section aria-labelledby="guard-title">
  <h2 id="guard-title">Scam and phishing extension <Pill>Not in stores yet</Pill></h2>
  <p>
    Hüter Guard is an extension for Edge and Firefox. It is made to block known phishing, malware and scam sites, trackers and
    crypto miners, to warn about addresses that imitate well-known ones, to say no to cookie banners, to mark search results
    and to check a pasted message for signs of a scam.
  </p>
  <p>
    It is built, but it is in no browser store yet, so there is nothing to install with a click. Hüter can't tell whether it is
    in one of your browsers.
  </p>
  <p>
    If you build it yourself the ordinary way, it uses small sample lists and <strong>gives no protection</strong>. The page
    says how to build it with the real lists.
  </p>
  {#if error}<p role="alert">{error}</p>{/if}
  <Button onclick={open}>Read how to try it</Button>
</section>

<style>
  section {
    display: grid;
    justify-items: start;
    gap: var(--hu-space-3);
    padding: var(--hu-space-5);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  h2 {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-3);
    font: 700 1.125rem / 1.35 var(--hu-font-display);
  }

  p {
    max-width: 68ch;
    color: var(--hu-text-2);
  }
</style>
