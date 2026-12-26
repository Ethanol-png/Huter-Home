<script lang="ts">
  import { onMount } from 'svelte';

  import { dashboard } from './lib/dashboard.svelte';
  import { modules } from './lib/modules';
  import { href, route } from './lib/route.svelte';
  import { onScanAsked } from './lib/scan/api';
  import { update } from './lib/update/store.svelte';
  import { scan } from './modules/scan/store.svelte';
  import Help from './screens/Help.svelte';
  import Helper from './screens/Helper.svelte';
  import Module from './screens/Module.svelte';
  import Overview from './screens/Overview.svelte';
  import Settings from './screens/Settings.svelte';
  import ToFix from './screens/ToFix.svelte';
  import Undo from './screens/Undo.svelte';
  import ScanOffers from './shell/ScanOffers.svelte';
  import SideBar from './shell/SideBar.svelte';
  import TitleBar from './shell/TitleBar.svelte';

  const fixed = {
    overview: Overview,
    'to-fix': ToFix,
    undo: Undo,
    helper: Helper,
    help: Help,
    settings: Settings,
  } as const;

  let main: HTMLElement;
  let first = true;

  const module = $derived(modules.find((m) => m.id === route.page));
  const Screen = $derived(route.page in fixed ? fixed[route.page as keyof typeof fixed] : undefined);

  onMount(dashboard.refresh);

  // Only if the person switched it on.
  onMount(() => void update.lookIfAsked());

  // Asked for by the right-click menu or a drop: go to the scan it asked for.
  onMount(() => {
    const go = async () => {
      if (await scan.startAsked()) location.hash = href('scan');
    };
    void go();
    // Asked for again while Hüter is open.
    return onScanAsked(() => void go());
  });

  // After a move to another screen, start at its top and let screen readers
  // read it.
  $effect(() => {
    void route.page;
    if (first) {
      first = false;
      return;
    }
    main.scrollTop = 0;
    main.focus({ preventScroll: true });
  });
</script>

<div class="app">
  <TitleBar />
  <SideBar />
  <ScanOffers />
  <main bind:this={main} tabindex="-1">
    {#if module}
      {#key module.id}<Module {module} />{/key}
    {:else if Screen}
      <Screen />
    {/if}
  </main>
</div>

<style>
  .app {
    display: grid;
    grid-template: 'title title' auto 'side main' minmax(0, 1fr) / 252px minmax(0, 1fr);
    height: 100vh;
  }

  main {
    grid-area: main;
    padding: 24px 32px;
    overflow-y: auto;
  }

  main:focus {
    outline: none;
  }

  /* A small window or large text: the side bar moves above the page. */
  @media (max-width: 760px) {
    .app {
      grid-template: 'title' auto 'side' auto 'main' minmax(0, 1fr) / minmax(0, 1fr);
    }

    main {
      padding: 16px;
    }
  }
</style>
