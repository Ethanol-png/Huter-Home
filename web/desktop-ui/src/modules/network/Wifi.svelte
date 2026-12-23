<script lang="ts">
  import { onMount } from 'svelte';
  import { Button, StatusIcon, type StatusName } from '@huter/design-system';

  import type { Report } from '../../lib/bindings/network/Report';
  import Card from '../drive/Card.svelte';
  import Note from '../drive/Note.svelte';
  import type { NetworkApi, Wifi } from './api';
  import { advice, country, sentence, signal } from './words';

  let { api }: { api: NetworkApi } = $props();

  let wifi = $state.raw<Wifi>();
  let dns = $state.raw<Report>();
  let wifiError = $state('');
  let dnsError = $state('');

  const points = $derived([...(wifi?.nearby.points ?? [])].sort((a, b) => b.signal - a.signal));
  const joined = $derived(wifi?.nearby.joined);
  const says = $derived(wifi && advice(wifi.advice));

  async function lookAtWifi() {
    wifiError = '';
    try {
      wifi = await api.wifi();
    } catch (thrown) {
      wifiError = sentence(thrown);
    }
  }

  async function lookAtDns() {
    dnsError = '';
    try {
      dns = await api.dns();
    } catch (thrown) {
      dnsError = sentence(thrown);
    }
  }

  onMount(() => void Promise.all([lookAtWifi(), lookAtDns()]));

  const answers = $derived.by((): { status: StatusName; text: string }[] => {
    if (!dns) return [];
    const list: { status: StatusName; text: string }[] = [];
    list.push(
      dns.works ? { status: 'good', text: 'Looking names up works.' } : { status: 'attention', text: "Names can't be looked up, so websites won't open." },
    );
    list.push(
      dns.encryption === null
        ? { status: 'unknown', text: "Whether the questions are encrypted couldn't be read." }
        : dns.encryption === 'off'
          ? { status: 'attention', text: 'The questions are not encrypted. Your provider, or anyone on the same Wi-Fi, can see which sites you open.' }
          : { status: 'good', text: `The questions are encrypted${dns.encryption === 'when-possible' ? ' whenever the network allows it' : ''}.` },
    );
    list.push(
      dns.filters === null
        ? { status: 'unknown', text: "Whether dangerous sites are blocked couldn't be tested." }
        : dns.filters
          ? { status: 'good', text: 'Known dangerous sites are blocked.' }
          : { status: 'attention', text: 'Known dangerous sites are not blocked. A safe DNS provider does that for free.' },
    );
    if (dns.invents_answers) {
      list.push({ status: 'attention', text: "Names that don't exist lead somewhere anyway. Some providers do that to show their own page." });
    }
    return list;
  });
</script>

<Card title="Wi-Fi around you">
  {#snippet aside()}<Button kind="quiet" icon="updates" onclick={lookAtWifi}>Look again</Button>{/snippet}
  {#if wifiError}<Note status="info">{wifiError}</Note>{/if}
  {#if wifi && says}
    <div class="line"><StatusIcon status={says.status} /><p>{says.text}</p></div>
    {#if joined}<p>This PC receives at up to {joined.receive_mbps} Mbps and sends at up to {joined.send_mbps} Mbps.</p>{/if}
    {#if points.length}
      <!-- Scrolls, so the keyboard has to reach it. -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div class="scroll" role="region" aria-label="Wi-Fi networks" tabindex="0">
        <table>
          <thead><tr><th>Network</th><th>Band</th><th>Channel</th><th>Signal</th></tr></thead>
          <tbody>
            {#each points as point (`${point.address} ${point.band}`)}
              <tr>
                <td>{point.name ?? 'Hidden network'}{point.address === joined?.point ? ' (yours)' : ''}</td>
                <td>{point.band} GHz</td>
                <td>{point.channel}</td>
                <td>
                  <span class="bar" aria-hidden="true"><span style:width="{Math.max(4, Math.min(100, (point.signal + 95) * 1.7))}%"></span></span>
                  {signal(point.signal)} ({point.signal} dBm)
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
  {:else if !wifiError}
    <p role="status">Listening…</p>
  {/if}
</Card>

<Card title="Looking names up (DNS)">
  {#snippet aside()}<Button kind="quiet" icon="updates" onclick={lookAtDns}>Check again</Button>{/snippet}
  <p>Before a website opens, this PC asks a server where to find it. The test asks for a few harmless names.</p>
  {#if dnsError}<Note status="attention">{dnsError}</Note>{/if}
  {#if dns}
    {#each answers as answer (answer.text)}
      <div class="line"><StatusIcon status={answer.status} /><p>{answer.text}</p></div>
    {/each}
    <ul>
      {#each dns.servers as server (server.address)}
        <li>
          {server.who ?? 'Server'}
          {server.address}: {server.answer_ms === null ? "didn't answer" : `answered in ${server.answer_ms} ms`}
        </li>
      {/each}
      {#if dns.asked_by}
        <li>
          The internet sees the questions come from {dns.asked_by.who ?? dns.asked_by.address}{dns.asked_by.country
            ? `, registered in ${country(dns.asked_by.country)}`
            : ''}. With a VPN on, this should be the VPN's.
        </li>
      {/if}
    </ul>
  {:else if !dnsError}
    <p role="status">Checking…</p>
  {/if}
</Card>

<style>
  p,
  li {
    color: var(--hu-text-2);
    overflow-wrap: anywhere;
  }

  ul {
    display: grid;
    gap: 6px;
  }

  .line {
    display: flex;
    gap: var(--hu-space-3);
  }

  .scroll {
    max-height: 420px;
    overflow: auto;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--hu-size-14);
  }

  th,
  td {
    padding: 8px 12px 8px 0;
    border-bottom: 1px solid var(--hu-border);
    text-align: left;
    white-space: nowrap;
  }

  .bar {
    display: inline-block;
    width: 80px;
    height: 8px;
    margin-right: 8px;
    border-radius: 4px;
    background: var(--hu-chip);
  }

  .bar span {
    display: block;
    height: 100%;
    border-radius: 0 4px 4px 0;
    background: var(--hu-info-text);
  }
</style>
