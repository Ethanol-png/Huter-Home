import { invoke } from '@tauri-apps/api/core';

import { inApp } from '../backend';

export type Method =
  | 'password-authenticator'
  | 'password'
  | 'post-quantum'
  | 'post-quantum-authenticator';
export type Cipher = 'xchacha20-poly1305' | 'aes-256-gcm' | 'aes-256-gcm-siv';

/** One line in a menu. The words come from `hu-vault`, in `menu.rs`. */
export interface Choice<Id extends string = string> {
  id: Id;
  label: string;
  detail: string;
  tag: string | null;
  protects: string;
  limit: string;
}

export interface Menus {
  types: Choice<Method>[];
  ciphers: Choice<Cipher>[];
}

export async function loadMenus(): Promise<Menus> {
  if (inApp) return invoke<Menus>('drive_menus');
  const { default: menus } = await import('./menus.sample.json');
  return menus as Menus;
}

export const needsAuthenticator = (method: Method) => method.endsWith('authenticator');
export const needsKeyFile = (method: Method) => method.startsWith('post-quantum');
