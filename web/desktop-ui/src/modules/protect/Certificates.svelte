<script lang="ts">
  import { Button } from '@huter/design-system';
  import { onMount } from 'svelte';

  import type { Roots } from '../../lib/bindings/certificates/Roots';
  import { pc } from '../../lib/pc/api';
  import { reveal } from '../../lib/reveal';

  let roots = $state.raw<Roots | null>(null);
  let error = $state<string | null>(null);
  let busy = $state(false);
  /** Whether the person clicked. What loads on its own doesn't scroll. */
  let asked = $state(false);

  async function load() {
    busy = true;
    error = null;
    try {
      roots = await (await pc()).rootCertificates();
    } catch (reason) {
      error = String(reason);
    } finally {
      busy = false;
    }
  }

  function again() {
    asked = true;
    void load();
  }

  const day = (at: string) => new Date(at).toLocaleDateString('en', { dateStyle: 'medium' });

  onMount(load);
</script>

<section aria-labelledby="certificates-title" aria-busy={busy}>
  <h2 id="certificates-title">Trusted root certificates</h2>
  <p class="note">
    Whoever holds the key of a root certificate can make websites and programs look genuine to this PC. These ones were
    added to this PC or are not recognised by Hüter. That is often fine: work PCs, antivirus programs that filter the web
    and developer tools add them for good reasons. Hüter doesn't judge them and changes nothing. This list is not proof:
    someone with administrator rights could hide one.
  </p>
  {#if roots}
    {#if roots.not_read.length > 0}
      <ul aria-label="Not read">
        {#each roots.not_read as store (store)}
          <li>{store}: not read in full, so this list may be wrong or incomplete.</li>
        {/each}
      </ul>
    {/if}
    {#if roots.certificates.length > 0}
      <ul class="list" aria-label="Added or not recognised certificates">
        {#each roots.certificates as certificate, index (certificate.thumbprint ?? index)}
          <li>
            <strong><bdi>{certificate.name ?? "Name couldn't be read"}</bdi></strong>
            <span class="note">Issued by <bdi>{certificate.issuer ?? "someone whose name couldn't be read"}</bdi>.</span>
            <span class="note">{certificate.expires ? `Expires ${day(certificate.expires)}.` : "Expiry couldn't be read."}</span>
            <span class="note">Found in: {certificate.found.join(', ')}.</span>
            <span class="note">Thumbprint: <span class="print">{certificate.thumbprint ?? "couldn't be read"}</span></span>
          </li>
        {/each}
      </ul>
    {:else if roots.not_read.length === 0}
      <p>None found: every trusted root here is Windows' own.</p>
    {/if}
    <p class="note">Left out as Windows' own: {roots.windows_own}.</p>
  {/if}
  <Button onclick={again} disabled={busy}>{busy ? 'Looking' : 'Check the list again'}</Button>
  {#if error}<p role="alert" {@attach asked && reveal}>{error}</p>{/if}
</section>

<style>
  section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    justify-items: start;
    gap: var(--hu-space-3);
    padding: var(--hu-space-5);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  h2 {
    font: 700 1.125rem / 1.35 var(--hu-font-display);
  }

  .note {
    max-width: 68ch;
    color: var(--hu-text-2);
    font-size: var(--hu-size-14);
  }

  ul {
    display: grid;
    gap: var(--hu-space-2);
    justify-self: stretch;
    overflow-wrap: anywhere;
  }

  .print {
    font-family: var(--hu-font-mono, monospace);
  }

  .list li {
    display: grid;
    gap: 4px;
    padding: var(--hu-space-3) 0;
    border-top: 1px solid var(--hu-border);
    overflow-wrap: anywhere;
  }
</style>
