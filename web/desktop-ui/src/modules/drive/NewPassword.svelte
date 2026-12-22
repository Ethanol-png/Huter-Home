<script lang="ts">
  import Field from './Field.svelte';
  import { guessTime, type DriveApi, type Strength } from './api';

  interface Props {
    api: DriveApi;
    label: string;
    /** Words an attacker would try first, such as the drive's name. */
    name?: string;
    password: string;
    /** True once it is strong enough and typed the same twice. */
    ready: boolean;
  }

  let { api, label, name = '', password = $bindable(), ready = $bindable() }: Props = $props();

  let again = $state('');
  let strength = $state<Strength>();

  $effect(() => {
    const asked = password;
    if (!asked) {
      strength = undefined;
      return;
    }
    void api.strength(asked, name).then((result) => {
      if (asked === password) strength = result;
    });
  });

  const mismatch = $derived(again !== '' && again !== password);
  $effect(() => {
    ready = Boolean(strength?.good_enough) && again === password;
  });
</script>

<div class="pair">
  <Field {label} secret autocomplete="new-password" bind:value={password} hint="Four or more unrelated words work well." />
  <Field
    label="{label} again"
    secret
    autocomplete="new-password"
    bind:value={again}
    {...mismatch ? { error: "These two don't match yet." } : {}}
  />
</div>
{#if strength}
  <div class="strength" role="status">
    <meter min="0" max="4" value={strength.score} aria-label="Password strength"></meter>
    <span>
      {#if strength.good_enough}
        Good. One fast PC would need {guessTime(strength.seconds_to_guess)} to guess it.
      {:else}
        Too easy to guess. {strength.tip ?? 'Add another word or two.'}
      {/if}
    </span>
  </div>
{/if}

<style>
  .pair {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 280px), 1fr));
    align-items: start;
    gap: var(--hu-space-4);
  }

  .strength {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--hu-space-2) var(--hu-space-4);
    color: var(--hu-text-2);
    font-size: var(--hu-size-14);
  }

  meter {
    width: 140px;
    height: 10px;
  }
</style>
