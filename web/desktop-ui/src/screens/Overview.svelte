<script lang="ts">
  import { dashboard } from '../lib/dashboard.svelte';
  import Areas from '../overview/Areas.svelte';
  import Hero from '../overview/Hero.svelte';
  import QuickActions from '../overview/QuickActions.svelte';
  import SuiteCards from '../overview/SuiteCards.svelte';
  import ScreenHeader from '../shell/ScreenHeader.svelte';
  import Search from '../shell/Search.svelte';
</script>

<ScreenHeader
  title="Overview"
  intro="Your PC, router and drive in one place. Nothing changes without your click."
>
  <Search />
</ScreenHeader>
<Hero dashboard={dashboard.data} error={dashboard.error} busy={dashboard.busy} refresh={dashboard.refresh} />
<QuickActions />
<SuiteCards findings={dashboard.findings} />
<Areas areas={dashboard.data?.overview.areas ?? []} findings={dashboard.findings} />
