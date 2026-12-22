/** Everything Hüter Guard remembers. It all stays in this browser. */
export interface Settings {
  /** Block sites on the danger list. */
  threats: boolean;
  /** Warn about addresses that imitate a well-known one. */
  lookalikes: boolean;
  trackers: boolean;
  miners: boolean;
  /** Say no in cookie banners. */
  cookies: boolean;
  /** Mark links on search result pages. */
  search: boolean;
  /** Point out the address the first time a site asks for a password. */
  loginHint: boolean;
  /** Sites the person said are fine. */
  allowed: string[];
  /** Sites where trackers and cookie banners are left alone, because blocking broke something. */
  paused: string[];
}

export type Switch = { [K in keyof Settings]: Settings[K] extends boolean ? K : never }[keyof Settings];

export const DEFAULTS: Settings = {
  threats: true,
  lookalikes: true,
  trackers: true,
  miners: true,
  cookies: true,
  search: true,
  loginHint: true,
  allowed: [],
  paused: [],
};

export async function readSettings(): Promise<Settings> {
  return (await chrome.storage.local.get({ ...DEFAULTS })) as unknown as Settings;
}

export async function writeSettings(change: Partial<Settings>): Promise<void> {
  await chrome.storage.local.set(change);
}

export function withSite(sites: readonly string[], site: string): string[] {
  return sites.includes(site) ? [...sites] : [...sites, site].sort();
}

export function withoutSite(sites: readonly string[], site: string): string[] {
  return sites.filter((other) => other !== site);
}
