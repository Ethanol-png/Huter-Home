/**
 * A pretend router for looking at the screens in a plain browser. It lives in
 * memory, changes nothing, and the title bar says that it is sample data.
 * `?router=none` or `?router=away` shows the other states, `?router=bare` a router
 * without WireGuard.
 */
import type { HomeDevice } from '../../lib/bindings/router/HomeDevice';
import type { Here } from '../../lib/bindings/router/Here';
import type { Ports } from '../../lib/bindings/router/Ports';
import type { Router } from '../../lib/bindings/router/Router';
import type { Weak } from '../../lib/bindings/router/Weak';
import type { Wishes } from '../../lib/bindings/router/Wishes';
import type { RouterApi } from './api';

const fail = (code: string, text: string) => Promise.reject({ code, text });
const copy = <T>(value: T): T => structuredClone(value);
/** 22 December 2026, 07:30 UTC. */
const NOW = 1_797_924_600;

const QR = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><rect width="100" height="100" fill="#fff"/><g fill="none" stroke="#000" stroke-width="4"><path d="M12 12h20v20H12zM68 12h20v20H68zM12 68h20v20H12z"/></g><text x="50" y="54" text-anchor="middle" font-family="sans-serif" font-size="13">Sample</text></svg>`;

const weak = (id: string, status: Weak['status'], title: string, means: string, willDo: string, button: string | null = null): Weak => ({
  id,
  status,
  words: { title, label: null, short: null, means, will_do: willDo, button },
});

const wifi = (name: string, has_password = true) => ({ name, password: '', has_password });

const wishes: Wishes = {
  name: 'home',
  country: 'DE',
  home: wifi('Sample home'),
  guest: { on: false, wifi: wifi('', false), ports: [], internet: true },
  smart: { on: false, wifi: wifi('', false), ports: [], internet: true },
  dns: 'isp',
  encrypted_dns: false,
  force_dns: false,
  safe_search: false,
  block: [],
  https_only: true,
  upnp: true,
  block_bad_addresses: true,
  allow_addresses: [],
};

const here = (): Here => ({
  model: 'Sample Router AX',
  version: '25.12.7',
  address: '192.168.1.1',
  internet: true,
  capabilities: { wifi: true, wireguard: true, encrypted_dns: true, upnp: true },
  blocklist: { on: true, active: true, entries: 1800, checked_at: NOW - 3600, blocked: 12 },
  ports: ['lan1', 'lan2', 'lan3'],
  findings: [
    weak('upnp-on', 'attention', 'Programs may open ports by themselves', 'This is made-up text that shows where the explanation goes.', 'Turn UPnP off.', 'Turn off'),
    weak('no-guest-network', 'info', 'No Wi-Fi for guests', 'Visitors have to use your own Wi-Fi.', 'Turn on guest Wi-Fi under Wi-Fi and networks.'),
  ],
  set_up: true,
  wishes: copy(wishes),
  vpn: { can: 'ready', devices: [{ name: 'Phone', address: '10.90.0.2' }] },
  family: [],
  family_status: null,
  backups: [
    { id: 2, at: NOW - 3600, reason: 'change', topics: ['dns', 'dns.force'] },
    { id: 1, at: NOW - 86_400, reason: 'change', topics: ['wifi'] },
  ],
  pending: null,
  went_back: false,
});

const device = (more: Partial<HomeDevice> & Pick<HomeDevice, 'mac'>): HomeDevice => ({
  ip: '192.168.1.20',
  host: null,
  name: null,
  zone: 'home',
  online: true,
  known: true,
  first_seen: NOW - 86_400 * 30,
  private_address: false,
  paused: false,
  paused_by_hand: false,
  bedtime: null,
  ...more,
});

export function sampleRouter(): RouterApi {
  const which = new URLSearchParams(location.search).get('router');
  const router = here();
  if (which === 'bare') router.vpn = { can: 'no-wireguard', devices: [] };
  let state: 'here' | 'none' | 'away' = which === 'none' || which === 'away' ? which : 'here';
  let devices = [
    device({ mac: '02:00:00:00:00:01', name: 'Family tablet', ip: '192.168.1.21', bedtime: { from: '21:00', to: '07:00', days: ['mon', 'tue', 'wed', 'thu', 'sun'] } }),
    device({ mac: '02:00:00:00:00:02', host: 'unknown-phone', known: false, first_seen: NOW - 600, private_address: true, ip: '192.168.1.34' }),
    device({ mac: '02:00:00:00:00:03', name: 'Printer', online: false, ip: null }),
  ];
  let ports: Ports = {
    routers: [{ address: '192.168.1.1', name: 'Sample Router', open: [{ port: 27015, protocol: 'UDP', device: '192.168.1.20', device_port: 27015, name: 'A game', on: true, from: '', seconds: 0 }] }],
    closed: [],
  };

  const now = (): Router => {
    if (state === 'none') return { at: 'none', can_set_up: true };
    if (state === 'away') return { at: 'away', address: '192.168.1.1', why: { code: 'away', text: "The router doesn't answer." } };
    return { at: 'here', ...copy(router) };
  };

  const changed = (topics: string[]) => {
    const id = Math.max(0, ...router.backups.map((b) => b.id)) + 1;
    router.backups = [{ id, at: NOW, reason: 'change', topics }, ...router.backups];
  };

  const topicsOf = (next: Wishes) => {
    const before = router.wishes;
    const topics: string[] = [];
    if (next.name !== before.name) topics.push('router');
    if (next.home.name !== before.home.name || next.home.password) topics.push('wifi');
    if (next.guest.on !== before.guest.on) topics.push('networks.guest');
    if (next.smart.on !== before.smart.on) topics.push('networks.smart');
    if (next.dns !== before.dns || next.safe_search !== before.safe_search || next.block.join() !== before.block.join()) topics.push('dns');
    if (next.upnp !== before.upnp) topics.push('security.upnp');
    if (next.block_bad_addresses !== before.block_bad_addresses || next.allow_addresses.join() !== before.allow_addresses.join())
      topics.push('security.block_bad_addresses');
    return topics;
  };

  return {
    overview: async () => now(),
    look: async (address) => {
      if (address === '192.168.1.1') return { is: 'fresh', model: 'Sample Router AX', version: '25.12.7', fingerprint: null };
      if (address === '192.168.2.1') return { is: 'locked', fingerprint: null };
      if (address === '192.168.3.1') return { is: 'other' };
      return { is: 'nobody' };
    },
    setUp: async (_address, _fingerprint, password, newPassword) => {
      if (!newPassword && password !== 'sample password') return fail('password', 'The router refused that password.');
      state = 'here';
      return now();
    },
    plan: async (next) => {
      const topics = topicsOf(next);
      return topics.length ? topics : fail('no-change', 'The router already has these settings.');
    },
    apply: async (next) => {
      changed(topicsOf(next));
      const kept = (w: Wishes['home']) => ({ ...w, password: '', has_password: w.has_password || w.password !== '' });
      router.wishes = copy({
        ...next,
        home: kept(next.home),
        guest: { ...next.guest, wifi: kept(next.guest.wifi) },
        smart: { ...next.smart, wifi: kept(next.smart.wifi) },
      });
      return now();
    },
    fix: async (id) => {
      router.findings = router.findings.filter((f) => f.id !== id);
      changed(['security.upnp']);
      return now();
    },
    goBack: async (id) => {
      router.backups = router.backups.filter((b) => b.id !== id);
      router.wishes = copy(wishes);
      return now();
    },
    forget: async () => {
      state = 'none';
      return now();
    },
    devices: async () => copy(devices),
    deviceChange: async ({ mac, name, known, paused, bedtime }) => {
      devices = devices.map((d) => {
        if (d.mac !== mac) return d;
        return {
          ...d,
          name: name ?? d.name,
          known: known ?? d.known,
          paused: paused ?? d.paused,
          paused_by_hand: paused ?? d.paused_by_hand,
          bedtime: bedtime == null ? d.bedtime : bedtime === 'off' ? null : bedtime.set,
        };
      });
      return copy(devices);
    },
    familySave: async (profiles) => {
      router.family = profiles;
      const blocking = profiles.some((p) => p.blocked.length && p.devices.length);
      router.family_status = blocking ? { active: true, waiting: [], short_of_memory: false, checked_at: NOW } : null;
      return now();
    },
    vpnSetup: async (password) => {
      if (password !== 'sample password') return fail('password', 'The router refused that password.');
      router.vpn.can = 'ready';
      return now();
    },
    vpnAdd: async (name) => {
      router.vpn.devices.push({ name, address: `10.90.0.${router.vpn.devices.length + 2}` });
      return { qr_svg: QR, router: now() };
    },
    vpnSave: async (save) => save,
    vpnRemove: async (address) => {
      router.vpn.devices = router.vpn.devices.filter((d) => d.address !== address);
      return now();
    },
    firmwareLook: async () => ({ now: '25.12.7', newest: '25.12.8', update: true }),
    firmwarePrepare: async (password, percent) => {
      if (password !== 'sample password') return fail('password', 'The router refused that password.');
      percent(100);
      return { version: '25.12.8', model: 'Sample Router AX', label: 'Sample Router AX v1' };
    },
    firmwareInstall: async (label, step) => {
      if (label !== 'Sample Router AX v1') return fail('label', 'That is not what the label says.');
      step('writing');
      router.version = '25.12.8';
      return { agent_is_back: true, backup: 'C:\\Users\\Sample\\router-backup.tar.gz', router: now() };
    },
    firstFind: async (label, bytes) => {
      if (!/v\d/.test(label)) return fail('which-version', 'There are several hardware versions of this router. Type the one on the label, such as v1.');
      bytes(8_000_000);
      return { model: label, version: '25.12.7', file: 'openwrt-25.12.7-sample-factory.bin' };
    },
    firstSave: async () => true,
    ports: async () => copy(ports),
    portClose: async (_router, port) => {
      const all = ports.routers[0];
      const gone = all?.open.find((o) => o.port === port);
      if (all && gone) {
        all.open = all.open.filter((o) => o !== gone);
        ports = { ...ports, closed: [...ports.closed, gone] };
      }
      return copy(ports);
    },
    portReopen: async (port) => {
      const back = ports.closed.find((o) => o.port === port);
      if (back) {
        ports.routers[0]?.open.push(back);
        ports = { ...ports, closed: ports.closed.filter((o) => o !== back) };
      }
      return copy(ports);
    },
    fritzbox: async () => ({
      model: 'FRITZ!Box Sample',
      version: '8.00',
      update_ready: false,
      wifi: [{ name: 'Sample home', on: true, security: 'good' }],
      open_to_internet: false,
      upnp: true,
    }),
  };
}
