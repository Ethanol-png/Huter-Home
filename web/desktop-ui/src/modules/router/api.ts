// What the Router screen asks the app to do. No password or key ever comes back.
import { Channel, invoke } from '@tauri-apps/api/core';

import { inApp } from '../../lib/backend';
import type { FamilyProfile } from '../../lib/bindings/router/FamilyProfile';
import type { Problem } from '../../lib/bindings/Problem';
import type { DeviceChange } from '../../lib/bindings/router/DeviceChange';
import type { FirstImage } from '../../lib/bindings/router/FirstImage';
import type { FritzboxStatus } from '../../lib/bindings/router/FritzboxStatus';
import type { HomeDevice } from '../../lib/bindings/router/HomeDevice';
import type { Ports } from '../../lib/bindings/router/Ports';
import type { Router } from '../../lib/bindings/router/Router';
import type { Seen } from '../../lib/bindings/router/Seen';
import type { UpdateReady } from '../../lib/bindings/router/UpdateReady';
import type { UpdateStep } from '../../lib/bindings/router/UpdateStep';
import type { Updated } from '../../lib/bindings/router/Updated';
import type { Versions } from '../../lib/bindings/router/Versions';
import type { VpnAdded } from '../../lib/bindings/router/VpnAdded';
import type { Wishes } from '../../lib/bindings/router/Wishes';

export interface RouterApi {
  overview(): Promise<Router>;
  look(address: string): Promise<Seen>;
  setUp(address: string, fingerprint: string | null, password: string, newPassword: string): Promise<Router>;
  plan(wishes: Wishes): Promise<string[]>;
  apply(wishes: Wishes): Promise<Router>;
  fix(id: string): Promise<Router>;
  goBack(id: number): Promise<Router>;
  forget(): Promise<Router>;

  devices(): Promise<HomeDevice[]>;
  deviceChange(change: DeviceChange): Promise<HomeDevice[]>;

  familySave(profiles: FamilyProfile[]): Promise<Router>;
  vpnSetup(password: string): Promise<Router>;
  vpnAdd(name: string, host: string, everything: boolean): Promise<VpnAdded>;
  vpnSave(save: boolean): Promise<boolean>;
  vpnRemove(address: string): Promise<Router>;

  firmwareLook(): Promise<Versions>;
  firmwarePrepare(password: string, percent: (share: number) => void): Promise<UpdateReady>;
  firmwareInstall(label: string, step: (step: UpdateStep) => void): Promise<Updated>;
  firstFind(label: string, bytes: (bytes: number) => void): Promise<FirstImage>;
  firstSave(): Promise<boolean>;

  ports(): Promise<Ports>;
  portClose(router: string, port: number, protocol: string): Promise<Ports>;
  portReopen(port: number, protocol: string): Promise<Ports>;
  fritzbox(address: string, user: string, password: string): Promise<FritzboxStatus>;
}

const app: RouterApi = {
  overview: () => invoke('router_overview'),
  look: (address) => invoke('router_look', { address }),
  setUp: (address, fingerprint, password, newPassword) =>
    invoke('router_set_up', { address, fingerprint, password, newPassword }),
  plan: (wishes) => invoke('router_plan', { wishes }),
  apply: (wishes) => invoke('router_apply', { wishes }),
  fix: (id) => invoke('router_fix', { id }),
  goBack: (id) => invoke('router_go_back', { id }),
  forget: () => invoke('router_forget'),
  devices: () => invoke('router_devices'),
  deviceChange: (change) => invoke('router_device_change', { change }),
  familySave: (profiles) => invoke('router_family', { profiles }),
  vpnSetup: (password) => invoke('router_vpn_setup', { password }),
  vpnAdd: (name, host, everything) => invoke('router_vpn_add', { name, host, everything }),
  vpnSave: (save) => invoke('router_vpn_save', { save }),
  vpnRemove: (address) => invoke('router_vpn_remove', { address }),
  firmwareLook: () => invoke('router_firmware_look'),
  firmwarePrepare: (password, percent) =>
    invoke('router_firmware_prepare', { password, progress: new Channel(percent) }),
  firmwareInstall: (label, step) => invoke('router_firmware_install', { label, progress: new Channel(step) }),
  firstFind: (label, bytes) => invoke('router_first_find', { label, progress: new Channel(bytes) }),
  firstSave: () => invoke('router_first_save'),
  ports: () => invoke('router_ports'),
  portClose: (router, port, protocol) => invoke('router_port_close', { router, port, protocol }),
  portReopen: (port, protocol) => invoke('router_port_reopen', { port, protocol }),
  fritzbox: (address, user, password) => invoke('router_fritzbox', { address, user, password }),
};

export async function routerApi(): Promise<RouterApi> {
  return inApp ? app : (await import('./sample')).sampleRouter();
}

/** The sentence to show for whatever a command threw. */
export function problem(thrown: unknown): Problem {
  if (typeof thrown === 'object' && thrown && 'text' in thrown && 'code' in thrown) {
    return thrown as Problem;
  }
  return { code: 'unknown', text: 'Something went wrong. Try it again.' };
}
