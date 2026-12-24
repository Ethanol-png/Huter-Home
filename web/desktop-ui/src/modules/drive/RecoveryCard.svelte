<script lang="ts">
  import { Button } from '@huter/design-system';

  import Card from './Card.svelte';
  import Note from './Note.svelte';
  import { problem, type DriveApi } from './api';
  import { cardText, type CardWords } from './card';

  interface Props {
    api: DriveApi;
    card: CardWords;
    /** Where the drive is, so that the card isn't saved with it. */
    folder: string;
    ondone: () => void;
  }

  let { api, card, folder, ondone }: Props = $props();

  let kept = $state(false);
  let saved = $state(false);
  let error = $state('');

  async function save() {
    error = '';
    try {
      saved = (await api.saveCard(cardText(card), folder)) || saved;
    } catch (thrown) {
      error = problem(thrown).text;
    }
  }
</script>

<Card title="Your recovery card">
  <p>
    Print this or write it down, and keep it at home, away from the {card.kind}. Hüter can't show it again and nobody else has a
    copy.
  </p>
  <dl>
    <div>
      <dt>Recovery code</dt>
      <dd>{card.recoveryCode}</dd>
      <dd class="why">Opens the {card.kind} on its own if you lose the password, key file or phone. Treat it like a house key.</dd>
    </div>
    {#if card.setupKey}
      <div>
        <dt>Setup key</dt>
        <dd>{card.setupKey}</dd>
        <dd class="why">You need it the first time you open the {card.kind} on another PC, or to set up a new phone.</dd>
      </div>
    {/if}
  </dl>
  {#if saved}<Note status="good">The card is saved. Move the file somewhere safe, or print it and delete it.</Note>{/if}
  {#if error}<Note status="attention">{error}</Note>{/if}
  <label><input type="checkbox" bind:checked={kept} /> I've stored this card somewhere safe</label>
  <div class="buttons">
    <Button kind="primary" disabled={!kept} onclick={ondone}>Continue</Button>
    <Button onclick={save}>Save as a text file</Button>
  </div>
</Card>

<style>
  p,
  .why {
    color: var(--hu-text-2);
  }

  dl {
    display: grid;
    gap: var(--hu-space-3);
  }

  dl > div {
    padding: var(--hu-space-4);
    border: 1px solid var(--hu-border-strong);
    border-radius: var(--hu-radius-control);
    background: var(--hu-panel);
  }

  dt {
    font-weight: 600;
    font-size: var(--hu-size-14);
  }

  dd:not(.why) {
    margin: 4px 0;
    font: 600 1.125rem / 1.5 var(--hu-font-mono);
    overflow-wrap: anywhere;
  }

  .why {
    font-size: var(--hu-size-14);
  }

  label {
    display: flex;
    align-items: center;
    gap: var(--hu-space-2);
    min-height: 24px;
  }

  input {
    width: 18px;
    height: 18px;
    accent-color: var(--hu-accent);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--hu-space-3);
  }
</style>
