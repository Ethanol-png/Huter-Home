<script lang="ts">
  import { Button, StatusIcon } from '@huter/design-system';
  import { onMount } from 'svelte';

  import type { Devices } from '../../lib/bindings/pc/Devices';
  import type { Driver } from '../../lib/bindings/pc/Driver';
  import { pc } from '../../lib/pc/api';
  import { date, number } from '../../lib/pc/words';

  let { maker }: { maker: string | null } = $props();

  let devices = $state.raw<Devices | null>(null);
  let error = $state<string | null>(null);

  onMount(async () => {
    try {
      devices = await (await pc()).pcDevices();
    } catch (reason) {
      error = String(reason);
    }
  });

  async function openUpdates() {
    error = null;
    try {
      await (await pc()).openSettings('clean.devices');
    } catch (reason) {
      error = String(reason);
    }
  }

  const added = $derived(devices?.drivers.filter((driver) => !driver.from_windows) ?? []);
  const own = $derived((devices?.drivers.length ?? 0) - added.length);

  const devicesOf = ({ devices: all }: Driver) =>
    all.length > 3 ? `${all.slice(0, 2).join(', ')} and ${all.length - 2} more` : all.join(', ');
</script>

{#if error}<p role="alert">{error}</p>{/if}

{#if devices}
  {#each devices.problems as { device, code, reason }, index (index)}
    <p class="problem">
      <StatusIcon status="attention" size={20} />
      <span><strong>{device}</strong> {reason} Windows' Device Manager calls this code {code}.</span>
    </p>
  {:else}
    <p class="problem"><StatusIcon status="good" size={20} /> Every device works.</p>
  {/each}

  <p>
    A driver lets Windows use a part of the PC. If everything works, an old one is nothing to worry about. Get newer ones
    only from Windows Update{maker ? ` or from ${maker}'s own support page` : " or from the maker's own support page"}.
    Hüter only lists them, because a wrong driver can break a PC.
  </p>
  <Button onclick={openUpdates}>Open Windows' optional updates</Button>
  {#if added.length > 0}
    <details>
      <summary>See {number(added.length)} {added.length === 1 ? 'driver' : 'drivers'} from other makers, oldest first</summary>
      <table>
        <thead>
          <tr><th scope="col">For</th><th scope="col">From</th><th scope="col">Date</th></tr>
        </thead>
        <tbody>
          {#each added as driver, index (index)}
            <tr>
              <th scope="row">{devicesOf(driver)}</th>
              <td>{driver.provider || 'Unknown'}<span>Version {driver.version}</span></td>
              <td>{driver.date ? date(driver.date) : 'Unknown'}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </details>
  {/if}
  <p class="own">{number(own)} more came with Windows, which keeps them up to date.</p>
{:else if !error}
  <p>Reading the list of drivers.</p>
{/if}

<style>
  p {
    max-width: 68ch;
    margin-bottom: var(--hu-space-4);
    color: var(--hu-text-2);
  }

  .problem {
    display: flex;
    gap: var(--hu-space-2);
    color: var(--hu-text);
  }

  .own {
    margin-top: var(--hu-space-4);
    color: var(--hu-text-3);
    font-size: var(--hu-size-14);
  }

  details {
    margin-top: var(--hu-space-4);
  }

  summary {
    cursor: pointer;
  }

  table {
    width: 100%;
    margin-top: var(--hu-space-3);
    border-collapse: collapse;
    font-size: var(--hu-size-14);
  }

  th,
  td {
    padding: var(--hu-space-2) var(--hu-space-3) var(--hu-space-2) 0;
    border-bottom: 1px solid var(--hu-border);
    text-align: left;
    vertical-align: top;
    overflow-wrap: anywhere;
  }

  thead th {
    color: var(--hu-text-3);
    font-weight: 600;
  }

  tbody th {
    font-weight: 600;
  }

  td span {
    display: block;
    color: var(--hu-text-3);
  }
</style>
