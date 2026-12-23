/**
 * A pretend home for looking at the screens in a plain browser. It lives in
 * memory, and the title bar says that it is sample data.
 */
import type { Device } from '../../lib/bindings/network/Device';
import type { Measured } from '../../lib/bindings/network/Measured';
import type { NetworkApi, Protection, Speeds } from './api';

const HOUR = 3_600_000;
const NOW = Date.UTC(2026, 5, 20, 18, 0);
const ago = (hours: number) => new Date(NOW - hours * HOUR).toISOString();
const later = <T>(value: T, ms = 150) => new Promise<T>((done) => setTimeout(() => done(structuredClone(value)), ms));

const device = (last: number, kind: Device['kind'], name: string | null, more: Partial<Device> = {}): Device => ({
  mac: `02:00:5e:00:53:${last.toString(16).padStart(2, '0')}`,
  addresses: [`192.0.2.${last}`],
  name,
  own_name: null,
  model: null,
  maker: null,
  kind,
  this_pc: false,
  new: false,
  online: true,
  made_up_address: false,
  first_seen: ago(2000),
  last_seen: ago(0),
  ...more,
});

const measured = (download: number, upload: number, delay: number): Measured => ({
  place: 'Hamburg, DE',
  download_mbps: download,
  upload_mbps: upload,
  delay: { ms: delay, jitter_ms: 1.4 },
  busy_download_ms: delay + 48,
  busy_upload_ms: delay + 31,
  grade: 'B',
  sent_again: 0.2,
});

const CHESS = 'C:\\Users\\Sample\\AppData\\Local\\Chess\\chess.exe';
const BROWSER = 'C:\\Program Files\\Browser\\browser.exe';

export function sampleNetwork(): NetworkApi {
  const empty = new URLSearchParams(location.search).get('sample') === 'empty';
  let devices: Device[] = [
    device(1, 'router', 'home.router', { maker: 'Sample Networks' }),
    device(20, 'computer', 'Study PC', { this_pc: true }),
    device(21, 'phone', "Ada's phone", { made_up_address: true }),
    device(22, 'tv', 'Living room TV', { model: 'Sample TV 55' }),
    device(23, 'printer', 'Printer', { maker: 'Sample Print', online: false, last_seen: ago(30) }),
    device(24, 'camera', null, { maker: 'Sample Cameras', new: true, first_seen: ago(1) }),
    device(25, 'smart-home', 'Hall lamp'),
    device(26, 'storage', 'Family storage'),
  ];
  const agreedAlready = new URLSearchParams(location.search).get('sample') === 'home';
  let speeds: Speeds = {
    agreed: agreedAlready,
    plan: { download_mbps: 100, upload_mbps: 40 },
    every: null,
    speeds: empty
      ? []
      : [96, 94, 95, 61, 58, 93, 95].map((mbps, i) => ({
          at: ago((7 - i) * 24),
          ...measured(mbps, mbps * 0.4, 14 + (i % 3)),
        })),
    enough_for_today: false,
  };
  let protection: Protection = {
    ready: true,
    networks: [{ id: '00000000-0000-4000-8000-000000000001', name: 'Home', kind: 'private' }],
    rules: empty
      ? []
      : [{ key: 'block-app-1', verdict: 'block', label: 'toolbar.exe', app: 'C:\\Toolbar\\toolbar.exe', country: null }],
    refuses_all: { public: false, private: false, work: false },
    travelling: false,
    locked_down: false,
  };
  let news = [CHESS];
  let stop = false;

  return {
    devices: (look) => later({ wifi: true, link_speed: 866_000_000, router: devices[0]?.mac ?? null, devices: empty && !look ? [] : devices }),
    changeDevice: async (mac, change) => {
      devices =
        change.kind === 'forget'
          ? devices.filter((d) => d.mac !== mac)
          : devices.map((d) => {
              if (d.mac !== mac) return d;
              return change.kind === 'accept' ? { ...d, new: false } : { ...d, own_name: change.name.trim() || null };
            });
    },
    doors: () =>
      later({
        doors: [
          { port: 21, used_for: 'file-transfer', risky: true, app: 'Old file server', path: 'C:\\FTP\\server.exe', reachable: true },
          { port: 445, used_for: 'file-sharing', risky: false, app: 'Windows', path: null, reachable: null },
          { port: 27036, used_for: 'other', risky: false, app: 'Game library', path: 'C:\\Games\\library.exe', reachable: false },
        ],
        shares: [{ name: 'Holiday photos' }],
      }),
    deviceDoors: () =>
      later([
        { mac: '02:00:5e:00:53:18', address: '192.0.2.24', port: 23, used_for: 'telnet', risky: true },
        { mac: '02:00:5e:00:53:01', address: '192.0.2.1', port: 443, used_for: 'web-page', risky: false },
      ]),
    apps: () =>
      later({
        apps: [
          {
            name: 'Browser',
            path: BROWSER,
            connections: [
              { address: '198.51.100.7', port: 443, count: 6, at_home: false, country: 'DE' },
              { address: '203.0.113.20', port: 443, count: 2, at_home: false, country: 'US' },
            ],
          },
          { name: 'Chess', path: CHESS, connections: [{ address: '203.0.113.80', port: 8443, count: 1, at_home: false, country: 'NL' }] },
          { name: "Windows or another person's app", path: null, connections: [{ address: '192.0.2.26', port: 445, count: 1, at_home: true, country: null }] },
        ],
        new: news,
      }),
    acceptApp: async (path) => {
      news = news.filter((p) => p !== path);
    },
    nameOf: (address) => later(address === '198.51.100.7' ? 'www.example.org' : null),
    dns: () =>
      later({
        servers: [{ address: '192.0.2.1', who: null, answer_ms: 9 }],
        works: true,
        encryption: 'off',
        filters: false,
        invents_answers: false,
        asked_by: { address: '198.51.100.53', country: 'DE', who: null },
      }),
    internet: () => later({ address: '198.51.100.99', country: 'DE', ports: [443], flaws: [] }),
    wifi: () => {
      const point = (name: string | null, last: string, channel: number, signal: number) => ({
        name,
        address: `02:00:5e:00:53:${last}`,
        band: '2.4' as const,
        channel,
        width: 20,
        center: 2407 + 5 * channel,
        signal,
      });
      return later({
        nearby: {
          points: [point('Home', 'a1', 1, -52), point('Neighbour', 'a2', 1, -58), point(null, 'a3', 2, -70), point('Café', 'a4', 11, -84)],
          joined: { point: '02:00:5e:00:53:a1', receive_mbps: 144, send_mbps: 115 },
        },
        advice: { kind: 'channel', channel: 6 },
      });
    },
    outages: () => later(empty ? [] : [{ from: ago(52), until: ago(51.6), open: false }]),
    speeds: () => later(speeds),
    testSpeed: async (agree, report) => {
      stop = false;
      for (const stage of ['delay', 'download', 'upload'] as const) {
        for (let done = 0; done <= 1; done += 0.25) {
          report({ stage, done, mbps: stage === 'delay' ? null : (stage === 'download' ? 95 : 38) * Math.min(1, 0.6 + done) });
          await later(null, 120);
          if (stop) return Promise.reject('The test was stopped.');
        }
      }
      speeds = {
        ...speeds,
        agreed: speeds.agreed || agree,
        speeds: [...speeds.speeds, { at: new Date(NOW).toISOString(), ...measured(94.6, 38.2, 15) }],
      };
      return speeds;
    },
    stopSpeed: async () => {
      stop = true;
    },
    setPlan: (plan) => later((speeds = { ...speeds, plan })),
    forgetSpeeds: () => later((speeds = { ...speeds, agreed: false, every: null, speeds: [] })),
    setSchedule: (every) => later((speeds = { ...speeds, every })),
    flaws: () =>
      later({
        released: '2026-01-05',
        devices: [
          {
            mac: devices[0]?.mac ?? '',
            same_model: false,
            total: 1,
            flaws: [{ cve: 'CVE-2000-0000', product: 'Sample Router', name: 'Sample Router command injection', added: '2025-06-01', ransomware: false }],
          },
        ],
      }),
    protection: () => later(protection),
    countries: async () => ['AP', 'DE', 'EU', 'FR', 'NL', 'US'],
    block: (target) => {
      const label = target.kind === 'app' ? (target.path.split('\\').pop() ?? '') : target.kind === 'country' ? target.country : target.name;
      const rule = {
        key: `block-${target.kind}-${label}`,
        verdict: 'block' as const,
        label,
        app: target.kind === 'app' ? target.path : null,
        country: target.kind === 'country' ? target.country : null,
      };
      if (target.kind === 'app') news = news.filter((p) => p !== target.path);
      return later((protection = { ...protection, rules: [...protection.rules.filter((r) => r.key !== rule.key), rule] }));
    },
    unblock: (key) => later((protection = { ...protection, rules: protection.rules.filter((r) => r.key !== key) })),
    setKind: (id, kind) =>
      later((protection = { ...protection, networks: protection.networks.map((n) => (n.id === id ? { ...n, kind } : n)) })),
    lockDown: (on) => later((protection = { ...protection, locked_down: on, refuses_all: { public: on, private: on, work: on } })),
    travel: (on) =>
      later(
        (protection = {
          ...protection,
          travelling: on,
          refuses_all: { ...protection.refuses_all, public: on },
          networks: protection.networks.map((n) => ({ ...n, kind: on ? 'public' : 'private' })),
        }),
      ),
    onNews: () => () => {},
  };
}
