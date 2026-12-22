import type { Blocklist } from '../../lib/bindings/router/Blocklist';

/** Plain words for the names the router uses for parts of its settings. */
const TOPICS: Record<string, string> = {
  router: "The router's name",
  networks: 'Which sockets belong to which network',
  'networks.lan': 'Your home network',
  'networks.guest': 'The guest network',
  'networks.smart': 'The smart-device network',
  wifi: 'Your Wi-Fi',
  'wifi.guest': 'The guest Wi-Fi',
  'wifi.smart': 'The smart-device Wi-Fi',
  dns: 'How website names are looked up',
  'dns.force': 'Devices that use their own lookup service',
  'firewall.forwards': 'Forwarded ports',
  vpn: 'The home VPN',
  'security.https_only': "The router's own page",
  'security.ssh': "The router's command line",
  'security.upnp': 'Opening ports (UPnP)',
  'security.close_open_doors': 'Access to the router from the internet',
  'security.block_bad_addresses': 'Blocking of known criminal networks',
  removed: 'Settings that Hüter added earlier are removed',
};

export const topic = (name: string) => TOPICS[name] ?? name;

export const reason = (name: string) => (name === 'restore' ? 'Before going back' : 'Before a change');

export const when = (seconds: number) =>
  new Date(seconds * 1000).toLocaleString('en', { dateStyle: 'medium', timeStyle: 'short' });

/** What the router says it is blocking. Never more than it really does. */
export function blocking({ active, entries, checked_at, blocked }: Blocklist): string {
  if (!active) return "Not blocking yet: the router has no list loaded. It tries again by itself.";
  const from = checked_at === null ? '' : ` The list is from ${when(checked_at)}.`;
  const stopped = blocked === null ? '' : ` Stopped since the firewall last started: ${blocked}.`;
  return `Blocking ${entries} listed networks.${from}${stopped}`;
}

export const DAYS = [
  { id: 'mon', name: 'Mon' },
  { id: 'tue', name: 'Tue' },
  { id: 'wed', name: 'Wed' },
  { id: 'thu', name: 'Thu' },
  { id: 'fri', name: 'Fri' },
  { id: 'sat', name: 'Sat' },
  { id: 'sun', name: 'Sun' },
] as const;
