import { Channel, invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

import { inApp } from '../../lib/backend';
import type { Every } from '../../lib/bindings/network/Every';
import type { Notes } from '../../lib/bindings/network/Notes';
import type { Advice } from '../../lib/bindings/network/Advice';
import type { App } from '../../lib/bindings/network/App';
import type { Device } from '../../lib/bindings/network/Device';
import type { DeviceDoor } from '../../lib/bindings/network/DeviceDoor';
import type { Nearby } from '../../lib/bindings/network/Nearby';
import type { Network } from '../../lib/bindings/network/Network';
import type { Outage } from '../../lib/bindings/network/Outage';
import type { OwnRule } from '../../lib/bindings/network/OwnRule';
import type { PcDoor } from '../../lib/bindings/network/PcDoor';
import type { Plan } from '../../lib/bindings/network/Plan';
import type { Progress } from '../../lib/bindings/network/Progress';
import type { Report } from '../../lib/bindings/network/Report';
import type { Share } from '../../lib/bindings/network/Share';
import type { Speed } from '../../lib/bindings/network/Speed';
import type { Target } from '../../lib/bindings/network/Target';
import type { View } from '../../lib/bindings/network/View';

export interface Devices {
  wifi: boolean;
  link_speed: number | null;
  /** The router's `mac` in the list, if it answered. */
  router: string | null;
  devices: Device[];
}

export type DeviceChange = { kind: 'accept' } | { kind: 'rename'; name: string } | { kind: 'forget' };

export interface Doors {
  /** `reachable` is whether the firewall lets others through to it. */
  doors: (PcDoor & { reachable: boolean | null })[];
  shares: Share[] | null;
}

export interface Apps {
  apps: App[];
  /** Files of the apps that used the network for the first time. */
  new: string[];
}

export interface Wifi {
  nearby: Nearby;
  advice: Advice;
}

export interface Speeds {
  agreed: boolean;
  plan: Plan | null;
  /** How often a test runs by itself, or null for never. */
  every: Every | null;
  /** Oldest first. */
  speeds: Speed[];
  enough_for_today: boolean;
}

export interface Protection {
  /** False when the service that makes changes isn't there. */
  ready: boolean;
  networks: Network[];
  rules: OwnRule[];
  refuses_all: { public: boolean; private: boolean; work: boolean };
  travelling: boolean;
  locked_down: boolean;
}

export type News = { kind: 'device'; name: string | null } | { kind: 'app'; name: string; path: string };

/** Everything the network screen can ask for. */
export interface NetworkApi {
  devices(look: boolean): Promise<Devices>;
  changeDevice(mac: string, change: DeviceChange): Promise<void>;
  doors(): Promise<Doors>;
  deviceDoors(): Promise<DeviceDoor[]>;
  apps(): Promise<Apps>;
  acceptApp(path: string): Promise<void>;
  nameOf(address: string): Promise<string | null>;
  dns(): Promise<Report>;
  internet(): Promise<View>;
  wifi(): Promise<Wifi>;
  outages(): Promise<Outage[]>;
  speeds(): Promise<Speeds>;
  testSpeed(agree: boolean, report: (progress: Progress) => void): Promise<Speeds>;
  stopSpeed(): Promise<void>;
  setPlan(plan: Plan | null): Promise<Speeds>;
  forgetSpeeds(): Promise<Speeds>;
  setSchedule(every: Every | null): Promise<Speeds>;
  flaws(): Promise<Notes>;
  protection(): Promise<Protection>;
  countries(): Promise<string[]>;
  block(target: Target): Promise<Protection>;
  unblock(key: string): Promise<Protection>;
  setKind(network: string, kind: 'public' | 'private'): Promise<Protection>;
  lockDown(on: boolean): Promise<Protection>;
  travel(on: boolean, safeDns: boolean): Promise<Protection>;
  /** Calls back when something new shows up. Returns how to stop listening. */
  onNews(callback: (news: News) => void): () => void;
}

const app: NetworkApi = {
  devices: (look) => invoke('network_devices', { look }),
  changeDevice: (mac, change) => invoke('network_change_device', { mac, change }),
  doors: () => invoke('network_doors'),
  deviceDoors: () => invoke('network_device_doors'),
  apps: () => invoke('network_apps'),
  acceptApp: (path) => invoke('network_accept_app', { path }),
  nameOf: (address) => invoke('network_name_of', { address }),
  dns: () => invoke('network_dns'),
  internet: () => invoke('network_internet', { agreed: true }),
  wifi: () => invoke('network_wifi'),
  outages: () => invoke('network_outages'),
  speeds: () => invoke('network_speeds'),
  testSpeed: (agree, report) => invoke('network_test_speed', { agree, progress: new Channel<Progress>(report) }),
  stopSpeed: () => invoke('network_stop_speed'),
  setPlan: (plan) => invoke('network_set_plan', { plan }),
  forgetSpeeds: () => invoke('network_forget_speeds'),
  setSchedule: (every) => invoke('network_set_schedule', { every }),
  flaws: () => invoke('network_flaws'),
  protection: () => invoke('network_protection'),
  countries: () => invoke('network_countries'),
  block: (target) => invoke('network_block', { target }),
  unblock: (key) => invoke('network_unblock', { key }),
  setKind: (network, kind) => invoke('network_set_kind', { network, kind }),
  lockDown: (on) => invoke('network_lock_down', { on }),
  travel: (on, safeDns) => invoke('network_travel', { on, safeDns }),
  onNews: (callback) => {
    const stop = listen<News>('network-news', (event) => callback(event.payload));
    return () => void stop.then((off) => off());
  },
};

export async function networkApi(): Promise<NetworkApi> {
  return inApp ? app : (await import('./sample')).sampleNetwork();
}
