<script lang="ts">
  import { dashboard } from '../lib/dashboard.svelte';
  import { href } from '../lib/route.svelte';
  import { update } from '../lib/update/store.svelte';
  import Areas from '../overview/Areas.svelte';
  import Hero from '../overview/Hero.svelte';
  import QuickActions from '../overview/QuickActions.svelte';
  import SuiteCards from '../overview/SuiteCards.svelte';
  import Trend from '../overview/Trend.svelte';
  import ScreenHeader from '../shell/ScreenHeader.svelte';
  import Search from '../shell/Search.svelte';
</script>

<ScreenHeader
  title="Overview"
  intro="Your PC, router and drive in one place. Nothing changes without your click."
>
  <Search />
</ScreenHeader>
{#if update.newer}
  <p class="update" role="status">
    Hüter {update.newer.version} is ready. <a href={href('settings')}>See the update</a>
  </p>
{/if}
<Hero dashboard={dashboard.data} error={dashboard.error} busy={dashboard.busy} refresh={dashboard.refresh} />
<Trend checked={dashboard.data} />
<QuickActions />
<SuiteCards findings={dashboard.findings} />
<Areas areas={dashboard.data?.overview.areas ?? []} findings={dashboard.findings} />

<style>
  .update {
    margin-bottom: var(--hu-space-4);
    color: var(--hu-text-2);
  }

  a {
    color: inherit;
  }
</style>
