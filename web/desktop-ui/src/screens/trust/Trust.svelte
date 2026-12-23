<!-- What Hüter says about itself, read from the project's own documents. -->
<script lang="ts">
  import crypto from '../../../../../crates/hu-crypto/README.md?raw';
  import architecture from '../../../../../docs/architecture.md?raw';
  import threats from '../../../../../docs/threat-model.md?raw';
  import { list, table } from '../../lib/doc-table';
  import { scanner } from '../../lib/scan/api';

  const contacts = table(architecture, 'Network calls');
  const risks = table(threats, 'Threats to Hüter itself').rows;
  const ciphers = table(crypto, 'hu-crypto').rows;
  const lists = [
    'What Hüter tries to protect against',
    "What it can't do",
    'Not covered yet',
  ].map((title) => ({ title, items: list(threats, title) }));

  const rules = scanner().then((api) => api.setup()).then((setup) => setup.rules_version);
</script>

<section aria-labelledby="contacts">
  <h2 id="contacts">What Hüter can contact, and why</h2>
  <p>Everything Hüter may contact. It is not a record of what this PC did contact.</p>
  <ul>
    {#each contacts.rows as [where, sent, why, when] (`${where} ${why}`)}
      <li>
        <strong>{where}</strong>
        <dl>
          <dt>What is sent</dt>
          <dd>{sent}</dd>
          <dt>Why</dt>
          <dd>{why}</dd>
          <dt>When</dt>
          <dd>{when}</dd>
        </dl>
      </li>
    {/each}
  </ul>
  {#each contacts.after as text (text)}<p>{text}</p>{/each}
</section>

<section aria-labelledby="rules">
  <h2 id="rules">Threat data for scans</h2>
  {#await rules then version}
    <p>Version {version}. It came with the app, and is not signed separately.</p>
  {:catch}
    <p>Hüter can't read which version of the threat data this PC has.</p>
  {/await}
</section>

<section aria-labelledby="model">
  <h2 id="model">What Hüter can and can't protect against</h2>
  {#each lists as { title, items } (title)}
    <h3>{title}</h3>
    <ul class="plain">
      {#each items as item (item)}<li>{item}</li>{/each}
    </ul>
  {/each}
  <h3>Threats to Hüter itself</h3>
  <ul>
    {#each risks as [someone, stops] (someone)}
      <li>
        <dl>
          <dt>Someone could try to</dt>
          <dd><strong>{someone}</strong></dd>
          <dt>What stops them today</dt>
          <dd>{stops}</dd>
        </dl>
      </li>
    {/each}
  </ul>
</section>

<section aria-labelledby="crypto">
  <h2 id="crypto">Cryptography</h2>
  <p>
    The published libraries Hüter uses. Left out of this list: the check of update signatures, and the TLS of
    connections over the internet.
  </p>
  <ul>
    {#each ciphers as [use, library, audit] (use)}
      <li>
        <strong>{use}</strong>
        <dl>
          <dt>Library</dt>
          <dd>{library}</dd>
          <dt>Independent audit of the library</dt>
          <dd>{audit}</dd>
        </dl>
      </li>
    {/each}
  </ul>
</section>

<style>
  section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--hu-space-3);
    overflow-wrap: anywhere;
  }

  h2 {
    font: 700 1.25rem / 1.35 var(--hu-font-display);
  }

  h3 {
    font: 700 1rem / 1.35 var(--hu-font-display);
  }

  ul {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--hu-space-3);
  }

  ul:not(.plain) li {
    padding: var(--hu-space-4);
    border: 1px solid var(--hu-border);
    border-radius: var(--hu-radius-card);
    background: var(--hu-card);
  }

  .plain {
    padding-left: var(--hu-space-5);
    list-style: disc;
  }

  dt {
    margin-top: var(--hu-space-2);
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }

  dd {
    margin: 0;
  }

  p {
    color: var(--hu-text-2);
  }
</style>
