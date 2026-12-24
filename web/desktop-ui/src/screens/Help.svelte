<script lang="ts">
  import PartNav from '../lib/PartNav.svelte';
  import { route } from '../lib/route.svelte';
  import Guide from '../modules/privacy/Guide.svelte';
  import ScreenHeader from '../shell/ScreenHeader.svelte';
  import Learn from './Learn.svelte';

  // Each part but "Learn" is one guide, and its id is the guide's.
  const PARTS = [
    { id: 'hacked', title: 'Been hacked?' },
    { id: 'accounts', title: 'Account checklist' },
    { id: 'password-manager', title: 'Password manager' },
    { id: 'two-factor', title: 'Two-step sign-in' },
    { id: 'ad-blocker', title: 'Ad blocker' },
    { id: 'phone-dns', title: 'Phone DNS' },
    { id: 'learn', title: 'Learn' },
  ] as const;

  const part = $derived(PARTS.find((p) => p.id === route.part)?.id ?? 'hacked');
</script>

<ScreenHeader title="Help and guides" intro="Checklists for when something is wrong, and for keeping it from happening." />

<PartNav page="help" label="Help and guides" parts={PARTS} current={part} />

<div class="part">
  {#if part === 'learn'}
    <Learn />
  {:else}
    {#key part}<Guide id={part} />{/key}
  {/if}
</div>

<style>
  .part {
    max-width: 960px;
  }
</style>
